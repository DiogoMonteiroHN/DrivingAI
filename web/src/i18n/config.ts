import { type Caminho, type CodigoLingua, REGISTO_LINGUAS } from "./linguas.ts";

// Línguas do site (PLANO §4.32): o caminho é curto (/pt, /br, /es, /en) e cada uma tem o
// seu código BCP 47 para <html lang> e hreflang. A lista vem do registo (`linguas.ts`).
export const LOCALES = REGISTO_LINGUAS.map((l) => l.caminho) as readonly Caminho[];
export type Locale = Caminho;
export const DEFAULT_LOCALE: Locale = "pt";

const porLingua = <K extends "codigo" | "nome" | "fuso" | "decimal">(k: K) =>
  Object.fromEntries(REGISTO_LINGUAS.map((l) => [l.caminho, l[k]])) as Record<Locale, (typeof REGISTO_LINGUAS)[number][K]>;

export const HTML_LANG: Record<Locale, CodigoLingua> = porLingua("codigo");

/** Nome de cada língua na própria língua (seletor de línguas). */
export const NOME_LINGUA: Record<Locale, string> = porLingua("nome");

/** As que o site oferece sem a base de dados (seletor, escolha pelo browser): todas menos as
 *  "em-preparacao" do registo. Com a base de dados, ver `linguasVisiveis` (lib/linguas.ts). */
export const LOCALES_VISIVEIS: readonly Locale[] = REGISTO_LINGUAS.filter((l) => l.estado !== "em-preparacao").map(
  (l) => l.caminho,
);

/** Cookies do site (só preferências; nada de seguimento). */
export const COOKIE_TEMA = "lapsmate-tema";
export const COOKIE_LINGUA = "lapsmate-lingua";
export type Tema = "claro" | "escuro";
export const temaValido = (v: string | undefined): Tema => (v === "escuro" ? "escuro" : "claro");
/** Página de uma sessão: simples (o que se vê primeiro) ou avançado, se o piloto o escolher. */
export const COOKIE_ANALISE = "lapsmate-analise";
export type Analise = "simples" | "avancado";
export const analiseValida = (v: string | undefined): Analise => (v === "avancado" ? "avancado" : "simples");

export const hasLocale = (l: string | undefined): l is Locale =>
  l !== undefined && (LOCALES as readonly string[]).includes(l);

/** Língua preferida a partir do Accept-Language (sem bibliotecas, RFC 9110), só entre as
 *  `permitidas`: primeiro a da mesma língua e país (pt-BR → br), depois a primeira do registo
 *  com a mesma língua (outro pt → pt; es-MX → es; en-US → en); o resto → pt. */
export function pickLocale(acceptLanguage: string | null, permitidas: readonly Locale[] = LOCALES_VISIVEIS): Locale {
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
  const candidatas = REGISTO_LINGUAS.filter((l) => permitidas.includes(l.caminho)).map((l) => {
    const [lingua, pais] = l.codigo.toLowerCase().split("-");
    return { caminho: l.caminho, lingua, pais };
  });
  for (const { sub } of langs) {
    const [primeira, ...resto] = sub;
    const mesma = candidatas.filter((c) => c.lingua === primeira);
    const certa = mesma.find((c) => resto.includes(c.pais)) ?? mesma[0];
    if (certa) return certa.caminho;
  }
  return DEFAULT_LOCALE;
}

/** Fuso horário de cada língua (as datas mostram-se assim, com o nome do fuso). */
export const FUSO: Record<Locale, string> = porLingua("fuso");

/** Separador decimal dos tempos (1:23,456 em pt, br e es; 1:23.456 em en). */
export const SEP_DECIMAL: Record<Locale, "," | "."> = porLingua("decimal");
