// ElevenLabs da conversa por voz (docs/CHAMADA.md, 3.1): os poucos pedidos que fazemos à API, a
// leitura de uma conversa (pedida por nós ou recebida no aviso do fim) e a assinatura do aviso.
// - Cada pedido tem um tempo máximo e nunca se repete sozinho: repetir podia criar ou gastar a dobrar.
// - O que vem de lá é dado, nunca instrução: só se aproveitam os campos esperados, já validados.
//   Uma resposta com outra forma conta como falha.
// - Os erros levam só um código. Nada do que a ElevenLabs escreveu, nem endereços, nem ids.

import { iguais } from "../site-servidor/handler.ts";
import { ESPERA, ID_CONVERSA, type LeituraConversa, LIMITES } from "./chamada-tipos.ts";

const API = "https://api.elevenlabs.io";
const TEMPO_MS = 8_000;
/** Uma conversa de 10 minutos, com a transcrição, cabe com folga. */
const MAX_RESPOSTA = 2 * 1024 * 1024;
/** Tolerância da hora na assinatura do aviso, em segundos. */
const TOLERANCIA_S = 300;

const ID = /^[A-Za-z0-9_-]{4,80}$/;
const SEGREDO_WEBHOOK = /^[A-Za-z0-9_-]{16,200}$/;
const BILHETE = /^[\x21-\x7e]{8,8192}$/;
const ESTADOS: readonly unknown[] = ["initiated", "in-progress", "processing", "done", "failed"];

const objeto = (v: unknown): Record<string, unknown> =>
  v && typeof v === "object" && !Array.isArray(v) ? v as Record<string, unknown> : {};
const inteiro = (v: unknown): v is number => typeof v === "number" && Number.isSafeInteger(v);

/** Lê o corpo de um pedido ou de uma resposta até `max` bytes (null = grande demais). */
export async function lerAte(r: Request | Response, max: number): Promise<string | null> {
  const partes: Uint8Array[] = [];
  let n = 0;
  const leitor = r.body?.getReader();
  while (leitor) {
    const { done, value } = await leitor.read();
    if (done) break;
    n += value.byteLength;
    if (n > max) {
      await leitor.cancel();
      return null;
    }
    partes.push(value);
  }
  const tudo = new Uint8Array(n);
  let i = 0;
  for (const p of partes) {
    tudo.set(p, i);
    i += p.byteLength;
  }
  return new TextDecoder().decode(tudo);
}

export const COM_LETRAS = /[\p{L}\p{N}]/u;
/** Sem caracteres invisíveis nem de controlo (nem meios caracteres), e com espaços simples. */
export const limpar = (t: string) => t.normalize("NFC").replace(/[\p{Cf}\p{Cs}\p{Co}]/gu, "").replace(/[\p{Cc}\s]+/gu, " ").trim();
/** O que o piloto disse de seguida, como uma só fala (null = nada, ou só pontuação). Corta por
 *  caracteres inteiros, como a base de dados os conta, e fica o fim: é o que falta responder. */
export function juntarFalas(falas: string[]): string | null {
  const fala = falas.map(limpar).filter((t) => COM_LETRAS.test(t)).join(" ");
  return [...fala].slice(-LIMITES.falaPiloto).join("").trim() || null;
}

/** O que o piloto ouviu de uma resposta, sem a frase de espera da ElevenLabs no princípio (nem o começo dela, se foi
 *  interrompida aí). */
export function semEspera(ouvido: string): string {
  const t = ouvido.trim();
  const cortado = t.replace(/(?:\.{2,}|…)$/u, "").trimEnd();
  for (const e of Object.values(ESPERA)) {
    if (t.startsWith(e)) return t.slice(e.length).trimStart();
    if (cortado && e.startsWith(cortado)) return "";
  }
  return ouvido;
}

/** Uma conversa da ElevenLabs: a resposta do GET ou o `data` do aviso (null = não serve). */
export function lerConversa(dados: unknown): LeituraConversa | null {
  const d = objeto(dados);
  const m = objeto(d.metadata);
  const segundos = m.call_duration_secs;
  const custo = m.cost_fiat ?? null;
  if (typeof d.conversation_id !== "string" || !ID_CONVERSA.test(d.conversation_id)) return null;
  if (!ESTADOS.includes(d.status)) return null;
  if (!inteiro(segundos) || segundos < 0 || segundos > 3600) return null;
  if (custo !== null && (typeof custo !== "number" || !(custo >= 0 && custo <= 50))) return null;
  // A última resposta. As entradas que só chamam uma ferramenta não têm texto, e as que só têm a frase de espera ficaram por
  // responder; vazia e interrompida, o piloto não a ouviu.
  const falas = (Array.isArray(d.transcript) ? d.transcript : []).map(objeto)
    .map((f) => f.role === "agent" && typeof f.message === "string" ? { ...f, message: semEspera(f.message) } : f);
  const ultima = falas.findLastIndex((f) => f.role === "agent" && typeof f.message === "string" && (f.interrupted === true || COM_LETRAS.test(f.message)));
  // O Postgres não aceita o carácter nulo.
  const dito = ultima < 0 ? "" : (falas[ultima].message as string).replaceAll("\0", "").slice(0, 12_000).toWellFormed();
  const fala = juntarFalas(falas.slice(ultima + 1).map((f) => f.role === "user" && typeof f.message === "string" ? f.message : ""));
  return {
    conversa: d.conversation_id,
    estado: d.status as LeituraConversa["estado"],
    segundos,
    custo_usd: custo,
    // Interrompida: `message` é o que se ouviu.
    ouvido: falas[ultima]?.interrupted === true ? dito : null,
    fala,
    antes: Array.isArray(d.transcript) ? dito : null,
  };
}

/** Os argumentos de liquidar_conversa. */
export const acerto = (c: Omit<LeituraConversa, "estado">) =>
  ({ p_conversa: c.conversa, p_segundos: c.segundos, p_custo_usd: c.custo_usd, p_ouvido: c.ouvido, p_fala: c.fala, p_antes: c.antes });

/** true se o aviso vem da ElevenLabs e é recente: `ElevenLabs-Signature: t=<unix>,v0=<hex>`, com o
 *  HMAC-SHA256 de "<t>.<corpo original>". */
export async function assinaturaValida(
  corpo: string, cabecalho: string | null, segredo: string, agoraS: number,
): Promise<boolean> {
  if (!cabecalho || cabecalho.length > 500 || !segredo) return false;
  const partes = cabecalho.split(",").map((p) => p.trim());
  const t = partes.find((p) => p.startsWith("t="))?.slice(2) ?? "";
  const v0 = partes.find((p) => p.startsWith("v0="))?.slice(3) ?? "";
  if (!/^\d{1,12}$/.test(t) || !/^[0-9a-f]{64}$/.test(v0)) return false;
  if (Math.abs(agoraS - Number(t)) > TOLERANCIA_S) return false;
  const enc = new TextEncoder();
  const chave = await crypto.subtle.importKey("raw", enc.encode(segredo), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const h = new Uint8Array(await crypto.subtle.sign("HMAC", chave, enc.encode(`${t}.${corpo}`)));
  return await iguais(v0, Array.from(h, (b) => b.toString(16).padStart(2, "0")).join(""));
}

/** Os pedidos à API, com a chave da conta. Todos lançam se a resposta não for a esperada. */
export function clienteElevenLabs(chave: string, pedir: typeof fetch, tempoMs = TEMPO_MS) {
  async function api(metodo: string, caminho: string, corpo?: unknown): Promise<{ status: number; dados: Record<string, unknown> }> {
    let r: Response;
    let texto: string | null;
    try {
      r = await pedir(API + caminho, {
        method: metodo,
        headers: { "xi-api-key": chave, Accept: "application/json", ...(corpo ? { "Content-Type": "application/json" } : {}) },
        body: corpo ? JSON.stringify(corpo) : undefined,
        redirect: "error",
        signal: AbortSignal.timeout(tempoMs),
      });
      texto = await lerAte(r, MAX_RESPOSTA);
    } catch {
      // Sem a mensagem original: podia trazer o endereço, com o id da conversa.
      throw new Error("elevenlabs sem resposta");
    }
    let dados: unknown = null;
    try {
      dados = JSON.parse(texto ?? "");
    } catch { /* não é JSON: quem pediu vê que faltam os campos */ }
    return { status: r.status, dados: objeto(dados) };
  }
  /** Igual, mas só aceita 2xx. */
  async function certo(metodo: string, caminho: string, corpo?: unknown) {
    const r = await api(metodo, caminho, corpo);
    if (r.status < 200 || r.status > 299) throw new Error(`elevenlabs ${r.status}`);
    return r.dados;
  }
  const texto = (v: unknown, forma: RegExp): string => {
    if (typeof v !== "string" || !forma.test(v)) throw new Error("elevenlabs resposta");
    return v;
  };

  return {
    /** Créditos que restam na conta (pode ser negativo, se já se passou do limite). */
    async saldo(): Promise<number> {
      const d = await certo("GET", "/v1/user/subscription");
      if (!inteiro(d.character_limit) || !inteiro(d.character_count)) throw new Error("elevenlabs resposta");
      return d.character_limit - d.character_count;
    },
    /** O bilhete de uso único para o browser, e a conversa a que pertence. */
    async bilhete(agente: string): Promise<{ token: string; conversa: string }> {
      const d = await certo("GET", `/v1/convai/conversation/token?agent_id=${encodeURIComponent(agente)}`);
      return { token: texto(d.token, BILHETE), conversa: texto(d.conversation_id, ID_CONVERSA) };
    },
    /** Lê uma conversa (null = não existe lá). */
    async conversa(id: string): Promise<LeituraConversa | null> {
      const r = await api("GET", `/v1/convai/conversations/${encodeURIComponent(id)}`);
      if (r.status === 404) return null;
      if (r.status !== 200) throw new Error(`elevenlabs ${r.status}`);
      const c = lerConversa(r.dados);
      if (c?.conversa !== id) throw new Error("elevenlabs resposta");
      return c;
    },
    /** Apaga uma conversa (respondem 204). Uma que já não existe também conta como apagada. */
    async apagar(id: string): Promise<void> {
      const { status } = await api("DELETE", `/v1/convai/conversations/${encodeURIComponent(id)}`);
      if (![200, 204, 404].includes(status)) throw new Error(`elevenlabs ${status}`);
    },
    async criarSegredo(nome: string, valor: string): Promise<string> {
      return texto((await certo("POST", "/v1/convai/secrets", { type: "new", name: nome, value: valor })).secret_id, ID);
    },
    async criarWebhook(nome: string, url: string): Promise<{ id: string; segredo: string }> {
      const d = await certo("POST", "/v1/workspace/webhooks", { settings: { auth_type: "hmac", name: nome, webhook_url: url } });
      return { id: texto(d.webhook_id, ID), segredo: texto(d.webhook_secret, SEGREDO_WEBHOOK) };
    },
    /** Liga o aviso e as repetições (vêm desligadas de origem). */
    async ligarRepeticoes(id: string, nome: string): Promise<void> {
      await certo("PATCH", `/v1/workspace/webhooks/${encodeURIComponent(id)}`, { is_disabled: false, name: nome, retry_enabled: true });
    },
    async criarAgente(config: Record<string, unknown>): Promise<string> {
      return texto((await certo("POST", "/v1/convai/agents/create", config)).agent_id, ID_CONVERSA);
    },
    async mudarAgente(id: string, config: Record<string, unknown>): Promise<void> {
      const d = await certo("PATCH", `/v1/convai/agents/${encodeURIComponent(id)}`, config);
      if (d.agent_id !== id) throw new Error("elevenlabs resposta");
    },
  };
}
