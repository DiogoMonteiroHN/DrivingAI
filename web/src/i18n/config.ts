// Línguas do site (PLANO §4.32): o caminho é curto (/pt, /br, /es, /en) e cada uma tem o
// seu código BCP 47 para <html lang> e hreflang.
export const LOCALES = ["pt", "br", "es", "en"] as const;
export type Locale = (typeof LOCALES)[number];
export const DEFAULT_LOCALE: Locale = "pt";

export const HTML_LANG: Record<Locale, string> = {
  pt: "pt-PT",
  br: "pt-BR",
  es: "es-ES",
  en: "en-GB",
};

export const hasLocale = (l: string): l is Locale => (LOCALES as readonly string[]).includes(l);

/** Língua preferida a partir do Accept-Language (sem bibliotecas): pt-BR → br; pt → pt;
 *  es → es; en → en; o resto → pt. */
export function pickLocale(acceptLanguage: string | null): Locale {
  const langs = (acceptLanguage ?? "")
    .split(",")
    .slice(0, 20)
    .map((p) => {
      const [tag, q] = p.trim().split(";q=");
      const qv = q === undefined ? 1 : Number(q);
      return { tag: tag.toLowerCase(), q: Number.isFinite(qv) ? qv : 0 };
    })
    .filter((x) => x.tag && x.q > 0)
    .sort((a, b) => b.q - a.q);
  for (const { tag } of langs) {
    if (tag === "pt-br") return "br";
    if (tag.startsWith("pt")) return "pt";
    if (tag.startsWith("es")) return "es";
    if (tag.startsWith("en")) return "en";
  }
  return DEFAULT_LOCALE;
}
