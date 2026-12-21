import "server-only";
import Anthropic from "@anthropic-ai/sdk";
import { createClient } from "@supabase/supabase-js";
import { ESQUEMA_RESPOSTA, type RespostaEngenheiro, validarResposta } from "./debrief";
import { configDebriefServidor } from "./site-servidor";
import { supabaseConfigurado } from "./supabase-cliente";

/** A IA do debrief (Claude, da Anthropic). A chave e o modelo escolhem-se no Super Admin →
 *  IA do debrief (chave no Vault do Supabase); o servidor lê-os com o código do servidor
 *  (DEBRIEF_SERVIDOR_TOKEN, gerado nessa página), no máximo a cada 60 s. Reserva, se o painel
 *  ainda não tiver nada: ANTHROPIC_API_KEY e DEBRIEF_MODELO. */
const MODELO_PADRAO = "claude-opus-5-5";
const modeloOk = (m: unknown): m is string => typeof m === "string" && /^claude-[a-z0-9-]{3,60}$/.test(m);
const chaveOk = (c: unknown): c is string => typeof c === "string" && /^[A-Za-z0-9_-]{20,260}$/.test(c);
/** Modelos que aceitam o "plano B" do servidor (outro modelo responde se este recusar). */
const COM_RESERVA = new Set(["claude-opus-5-5", "claude-opus-5", "claude-fable-5-2", "claude-fable-5-1"]);

export type ResultadoIa = { ok: true; r: RespostaEngenheiro } | { ok: false; erro: "configurar" | "falhou" };
/** De onde vem a chave. "codigo-errado": há código do servidor na Vercel mas não bate com o
 *  do painel (ex.: gerou-se um novo e ainda não se mudou a Vercel). */
export type ConfigIa = {
  chave: string | null;
  modelo: string;
  origem: "painel" | "ambiente" | "nenhuma";
  codigoErrado: boolean;
};

let guardada: { ate: number; cfg: ConfigIa } | null = null;

/** A chave e o modelo: os do Super Admin, ou os do ambiente como reserva. Guardados 60 s
 *  (5 s se a leitura falhou); `fresca` lê sempre (página do Super Admin). Uma chave do
 *  painel recusada pela Anthropic não passa para a reserva: o painel manda (decidido pelo
 *  Claude, o Diogo pode mudar). */
export async function configuracaoIa(opcoes?: { fresca?: boolean }): Promise<ConfigIa> {
  if (!opcoes?.fresca && guardada && Date.now() < guardada.ate) return guardada.cfg;
  let painel = null as { chave?: unknown; modelo?: unknown } | null;
  let falhou = false;
  let codigoErrado = false;
  const token = process.env.DEBRIEF_SERVIDOR_TOKEN;
  const sb = supabaseConfigurado();
  if (sb && token && /^[0-9a-f]{64}$/.test(token)) {
    // Pela função site-servidor quando SITE_SERVIDOR_TOKEN existe; senão (ou se falhar),
    // pelo caminho antigo, com a chave anon (fecha-se na migração 20261220024300).
    const pelaFuncao = await configDebriefServidor(token);
    let data: unknown = pelaFuncao?.valor ?? null;
    let error: unknown = null;
    if (!pelaFuncao) {
      const anon = createClient(sb.url, sb.chave, {
        auth: { persistSession: false, autoRefreshToken: false },
        global: { fetch: (u, i) => fetch(u, { ...i, signal: AbortSignal.timeout(5_000) }) },
      });
      ({ data, error } = await anon.rpc("config_debrief_servidor", { p_token: token }));
    }
    if (error) {
      falhou = true;
      console.error("debrief: configuração do painel indisponível");
    } else if (data && typeof data === "object") {
      painel = data as typeof painel;
    } else {
      codigoErrado = true;
      console.error("debrief: o DEBRIEF_SERVIDOR_TOKEN da Vercel não bate com o código do painel");
    }
  }
  const pc = painel?.chave;
  const pm = painel?.modelo;
  const amb = process.env.ANTHROPIC_API_KEY;
  const base = chaveOk(pc)
    ? { chave: pc, modelo: modeloOk(pm) ? pm : MODELO_PADRAO, origem: "painel" as const }
    : chaveOk(amb)
      ? { chave: amb, modelo: modeloOk(process.env.DEBRIEF_MODELO) ? process.env.DEBRIEF_MODELO : MODELO_PADRAO, origem: "ambiente" as const }
      : { chave: null, modelo: MODELO_PADRAO, origem: "nenhuma" as const };
  const cfg: ConfigIa = { ...base, codigoErrado };
  guardada = { ate: Date.now() + (falhou ? 5_000 : 60_000), cfg };
  return cfg;
}

export const iaConfigurada = async () => (await configuracaoIa()).chave !== null;

let cliente: { chave: string; c: Anthropic } | null = null;

/** Uma resposta do engenheiro. `sistema` = instruções + dados da sessão (iguais em toda a
 *  conversa: ficam em cache e custam menos a partir da 2.ª mensagem). */
export async function perguntarEngenheiro(
  sistema: string,
  mensagens: { role: "user" | "assistant"; content: string }[],
): Promise<ResultadoIa> {
  const { chave, modelo: MODELO } = await configuracaoIa();
  if (!chave) return { ok: false, erro: "configurar" };
  if (cliente?.chave !== chave) cliente = { chave, c: new Anthropic({ apiKey: chave, timeout: 25_000, maxRetries: 0 }) };
  const api = cliente.c;
  const pedir = (comReserva: boolean) =>
    api.beta.messages.create({
      model: MODELO,
      max_tokens: 4000,
      system: sistema,
      messages: mensagens,
      cache_control: { type: "ephemeral" },
      // Conversa: esforço baixo chega (respostas curtas, sobre dados já resumidos).
      output_config: { effort: "low", format: { type: "json_schema", schema: ESQUEMA_RESPOSTA } },
      ...(comReserva ? { betas: ["server-side-fallback-2026-07-01"], fallbacks: "default" as const } : {}),
    });
  try {
    let resposta;
    try {
      resposta = await pedir(COM_RESERVA.has(MODELO));
    } catch (e) {
      // Se o plano B (beta) for recusado, tenta uma vez sem ele.
      const doPlanoB = e instanceof Anthropic.BadRequestError && /fallback|beta/i.test(e.message);
      if (!doPlanoB || !COM_RESERVA.has(MODELO)) throw e;
      console.error("debrief: pedido recusado com reserva; sem reserva");
      resposta = await pedir(false);
    }
    if (resposta.stop_reason !== "end_turn") {
      console.error("debrief: resposta incompleta", resposta.stop_reason);
      return { ok: false, erro: "falhou" };
    }
    const texto = resposta.content.flatMap((b) => (b.type === "text" ? [b.text] : [])).join("");
    let dados: unknown = null;
    try {
      dados = JSON.parse(texto);
    } catch {
      dados = null;
    }
    const r = validarResposta(dados);
    if (!r) {
      console.error("debrief: resposta inválida");
      return { ok: false, erro: "falhou" };
    }
    return { ok: true, r };
  } catch (e) {
    if (e instanceof Anthropic.AuthenticationError) {
      console.error("debrief: chave da Anthropic recusada");
      guardada = null; // ler outra vez: a chave pode ter mudado no painel
      return { ok: false, erro: "configurar" };
    }
    console.error("debrief: falhou", e instanceof Anthropic.APIError ? e.status : e instanceof Error ? e.name : "erro");
    return { ok: false, erro: "falhou" };
  }
}
