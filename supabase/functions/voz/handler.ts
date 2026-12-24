// Voz da ElevenLabs para o que não é tempo real (PLANO §6, regra da voz de 20/12/2026):
// conversa, debrief, briefing, resumo do fim da sessão. A app manda o texto e a língua;
// o servidor devolve o som (PCM 16 bits, mono, 24 kHz: o que a app toca sem converter).
//
// - Só pilotos com sessão (JWT) e com plano pago (o grátis fica com as frases gravadas);
//   a chave da ElevenLabs nunca sai do servidor.
// - Texto validado e limpo (tamanho, caracteres de controlo); línguas e vozes só as
//   configuradas no servidor (nada vem do cliente): as línguas em beta ou ativas do registo
//   (`public.linguas`, passo 6.7) com uma voz escolhida no Super Admin.
// - Os números dizem-se por palavras (falado.ts): a voz baralha os algarismos. É esse texto que
//   vai para a ElevenLabs, que se conta nos limites e que dá a chave da cache (os sons feitos
//   com algarismos nunca voltam a sair).
// - Cache partilhada (a mesma frase na mesma voz não se paga duas vezes).
// - Limites que o cliente não escolhe: pedidos por minuto (todos) e caracteres por dia e
//   por hora (só os que custam).

import { textoFalado } from "./falado.ts";

/** Código de língua com país (pt-PT). */
export const CODIGO_LINGUA = /^[a-z]{2}-[A-Z]{2}$/;
/** Do texto recebido (o do ecrã, com algarismos). */
export const MAX_CHARS = 600;
/** Do texto por palavras: o máximo de cada pedido em public.gastar_voz. A 13–18 caracteres
 *  por segundo (medido) são até ≈ 76 s, 3,7 MB: cabe nos 4 MB que a app aceita. */
export const MAX_FALADO = 1000;
/** O som que a ElevenLabs devolve e a app toca: PCM 16 bits, mono, 24 kHz. */
export const FORMATO = "pcm_24000";

export interface Config {
  modelo: string;
  /** Voz de cada língua (código → id da voz). */
  vozes: Record<string, string | undefined>;
  /** Línguas em beta ou ativas, ou null se não se souber (base de dados sem resposta ou sem
   *  a migração do 6.7): aí vale só ter voz configurada. */
  linguas: readonly string[] | null;
}

export interface Deps {
  /** O piloto da sessão, ou null. */
  piloto(): Promise<string | null>;
  /** Conta o pedido; "limite" se passou o limite por minuto; "plano" sem plano pago. */
  pedir(user: string): Promise<"ok" | "limite" | "plano">;
  /** Conta os caracteres que vão custar; "limite" se passou. */
  gastar(user: string, chars: number): Promise<"ok" | "limite">;
  cacheLer(chave: string): Promise<Uint8Array | null>;
  cacheGuardar(chave: string, som: Uint8Array): Promise<void>;
  /** Gera o som na ElevenLabs. */
  sintetizar(voz: string, modelo: string, texto: string): Promise<Uint8Array>;
  sha256(texto: string): Promise<string>;
}

export type Resposta =
  | { status: number; som: Uint8Array; cache: boolean }
  | { status: number; erro: string };

/** O texto limpo (espaços juntos, sem controlo), ou null se não serve. */
export function limparTexto(t: unknown): string | null {
  if (typeof t !== "string") return null;
  // deno-lint-ignore no-control-regex
  if (/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u200b-\u200f\u2028-\u202e\ufeff]/.test(t)) return null;
  const s = t.replace(/\s+/g, " ").trim();
  if (s.length < 1 || s.length > MAX_CHARS) return null;
  return s;
}

export async function handle(body: unknown, cfg: Config, deps: Deps): Promise<Resposta> {
  const user = await deps.piloto();
  if (!user) return { status: 401, erro: "sem sessão" };
  if (typeof body !== "object" || body === null) return { status: 400, erro: "pedido inválido" };
  const { texto, lingua } = body as { texto?: unknown; lingua?: unknown };
  if (typeof lingua !== "string" || !CODIGO_LINGUA.test(lingua)) return { status: 400, erro: "língua desconhecida" };
  if (cfg.linguas !== null && !cfg.linguas.includes(lingua)) return { status: 400, erro: "língua desconhecida" };
  const voz = Object.hasOwn(cfg.vozes, lingua) ? cfg.vozes[lingua] : undefined;
  if (!voz) return { status: 503, erro: "voz por configurar" };
  const t = limparTexto(texto);
  if (!t) return { status: 400, erro: "texto inválido" };
  const pedido = await deps.pedir(user);
  if (pedido === "plano") return { status: 403, erro: "só nos planos pagos" };
  if (pedido === "limite") return { status: 429, erro: "limite" };
  const falado = textoFalado(t, lingua, MAX_FALADO);
  const chave = `${lingua}/${await deps.sha256(`${voz}|${cfg.modelo}|${FORMATO}|${falado}`)}.pcm`;
  const guardado = await deps.cacheLer(chave);
  if (guardado && guardado.byteLength > 0) return { status: 200, som: guardado, cache: true };
  if ((await deps.gastar(user, falado.length)) === "limite") return { status: 429, erro: "limite" };
  const som = await deps.sintetizar(voz, cfg.modelo, falado);
  if (som.byteLength === 0 || som.byteLength % 2 !== 0) return { status: 502, erro: "som inválido" };
  // Guardar na cache não pode estragar a resposta (fica para a próxima).
  await deps.cacheGuardar(chave, som).catch(() => {});
  return { status: 200, som, cache: false };
}
