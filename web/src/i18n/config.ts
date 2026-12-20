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

/** Nome de cada língua na própria língua (seletor de línguas). */
export const NOME_LINGUA: Record<Locale, string> = {
  pt: "Português (Portugal)",
  br: "Português (Brasil)",
  es: "Español",
  en: "English",
};

/** Cookies do site (só preferências; nada de seguimento). */
export const COOKIE_TEMA = "lapsmate-tema";
export const COOKIE_LINGUA = "lapsmate-lingua";
export type Tema = "claro" | "escuro";
export const temaValido = (v: string | undefined): Tema => (v === "escuro" ? "escuro" : "claro");

export const hasLocale = (l: string | undefined): l is Locale =>
  l !== undefined && (LOCALES as readonly string[]).includes(l);

/** Língua preferida a partir do Accept-Language (sem bibliotecas, RFC 9110): pt-BR → br;
 *  outro pt → pt; es → es; en → en; o resto → pt. */
export function pickLocale(acceptLanguage: string | null): Locale {
  const langs = (acceptLanguage ?? "")
    .split(",")
    .slice(0, 20)
    .map((p) => {
      const [tag, ...params] = p.split(";");
      const q = params.map((x) => /^\s*q\s*=\s*([\d.]+)\s*$/i.exec(x)).find(Boolean);
      const qv = q ? Number(q[1]) : 1;
      return { sub: tag.trim().toLowerCase().split("-"), q: Number.isFinite(qv) ? qv : 0 };
    })
    .filter((x) => x.sub[0] && x.q > 0)
    .sort((a, b) => b.q - a.q);
  for (const { sub } of langs) {
    const [primeira, ...resto] = sub;
    if (primeira === "pt") return resto.includes("br") ? "br" : "pt";
    if (primeira === "es") return "es";
    if (primeira === "en") return "en";
  }
  return DEFAULT_LOCALE;
}

/** Fuso horário de cada língua (as datas mostram-se assim, com o nome do fuso). */
export const FUSO: Record<Locale, string> = {
  pt: "Europe/Lisbon",
  br: "America/Sao_Paulo",
  es: "Europe/Madrid",
  en: "Europe/London",
};

/** Separador decimal dos tempos (1:23,456 em pt, br e es; 1:23.456 em en). */
export const SEP_DECIMAL: Record<Locale, "," | "."> = { pt: ",", br: ",", es: ",", en: "." };
