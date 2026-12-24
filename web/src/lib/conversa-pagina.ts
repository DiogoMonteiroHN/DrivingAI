// Conversa por voz no debrief: em que página se fala. A CSP só deixa ligar aos servidores de voz
// no documento da sessão aberto com ?falar=1 (src/lib/csp.ts), e essa regra lê-se nos dois lados:
// o proxy, para escolher a CSP; o ecrã, para saber se o documento aberto a tem.

export const PARAMETRO_FALAR = "falar";
const SESSAO = /^\/[a-z]{2}\/conta\/sessoes\/[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\/?$/i;

/** O endereço é o de uma sessão aberta para falar? */
export function paginaDaConversa(url: { pathname: string; searchParams: URLSearchParams }): boolean {
  return SESSAO.test(url.pathname) && url.searchParams.get(PARAMETRO_FALAR) === "1";
}

/** O documento foi carregado com esse endereço? Uma navegação interna do site muda o endereço mas
 *  fica com a CSP do primeiro documento: aí é preciso recarregar antes de falar. */
export function documentoDaConversa(perf: Pick<Performance, "getEntriesByType"> = performance): boolean {
  const nome = perf.getEntriesByType("navigation")[0]?.name;
  // Browser sem esta medida: não se sabe, e recarregar sempre seria um ciclo sem fim.
  if (nome === undefined) return true;
  return URL.canParse(nome) && paginaDaConversa(new URL(nome));
}
