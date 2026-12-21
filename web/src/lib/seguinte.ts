import type { Locale } from "@/i18n/config";

/** Para onde ir depois de entrar: só caminhos deste site, dentro da língua (nunca outro
 *  site, nunca "//", nunca "\"). Senão, o início. */
export function caminhoSeguinte(lang: Locale, pedido: string | null | undefined): string {
  const p = pedido ?? "";
  const ok = p.startsWith(`/${lang}/`) && p.length <= 200 && /^\/[A-Za-z0-9/_-]*$/.test(p) && !p.includes("//");
  return ok ? p : `/${lang}`;
}

/** O mesmo, mas null quando não há pedido válido (para quem tem o seu próprio destino por
 *  omissão, como o registo). */
export function seguinteOpcional(lang: Locale, pedido: string | null | undefined): string | null {
  const p = caminhoSeguinte(lang, pedido);
  return p === `/${lang}` ? null : p;
}
