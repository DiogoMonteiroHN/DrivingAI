// Cartão público da licença (passo 2.4/4.3).

/** Nome público válido (o mesmo formato que a base de dados aceita). */
export const NOME_PUBLICO = /^[A-Za-z0-9_.-]{3,24}$/;

/** O nome que vem no endereço, já validado (null se não serve). Não lança com um "%"
 *  estragado: aceita o valor descodificado ou não (a página e a imagem recebem-no de
 *  maneiras diferentes). */
export function nomeDoEndereco(v: string): string | null {
  let n = v;
  try {
    n = decodeURIComponent(v);
  } catch {
    return null;
  }
  return NOME_PUBLICO.test(n) ? n : null;
}

/** Endereço do cartão: /<língua>/piloto/<nome>/licenca, com o nome codificado. */
export function caminhoCartao(lang: string, nome: string): string {
  return `/${lang}/piloto/${encodeURIComponent(nome)}/licenca`;
}

/** Endereço completo (com o site), para copiar e partilhar. */
export function linkCartao(site: string | undefined, lang: string, nome: string): string {
  let base = "https://lapsmate.vercel.app";
  try {
    if (site) base = new URL(site).origin;
  } catch {
    /* fica o de omissão */
  }
  return base + caminhoCartao(lang, nome);
}
