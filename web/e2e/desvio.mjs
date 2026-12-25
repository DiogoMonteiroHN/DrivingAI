// SÓ PARA OS TESTES PONTA A PONTA (scripts/e2e.sh): corre no Deno antes das funções `chamada`,
// `chamada-modelo` e `chamada-fim` (deno run --preload) e manda para a nuvem a fingir (nuvem.mjs) o
// que elas pediriam à ElevenLabs e à Anthropic. O código das funções não muda, e o Deno corre só com
// rede local: um pedido que escapasse a isto era recusado.

const NUVEM = Deno.env.get("E2E_NUVEM");
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(NUVEM ?? "")) throw new Error("falta E2E_NUVEM (http://127.0.0.1:porta)");
const FORA = new Set(["api.elevenlabs.io", "api.anthropic.com"]);

const pedir = globalThis.fetch;
globalThis.fetch = (para, opcoes) => {
  const u = new URL(para instanceof Request ? para.url : para);
  return FORA.has(u.host) ? pedir(`${NUVEM}/${u.host}${u.pathname}${u.search}`, opcoes) : pedir(para, opcoes);
};
