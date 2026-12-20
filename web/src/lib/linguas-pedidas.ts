// Pedir uma língua nova (PLANO §4.32, passo 6.7). Os nomes vêm do browser/servidor
// (Intl.DisplayNames), na língua do site: nada de nomes escritos à mão.
import { REGISTO_LINGUAS } from "../i18n/linguas.ts";

/** Línguas que se podem pedir (ISO 639-1). */
export const LINGUAS_PEDIDO = [
  "fr", "it", "de", "nl", "pl", "ro", "cs", "sk", "hu", "sv", "da", "fi", "no", "el", "bg",
  "hr", "sl", "lt", "lv", "et", "ga", "mt", "tr", "uk", "ru", "ja", "zh", "ko", "ar",
  "pt", "es", "en",
] as const;

/** Países (ISO 3166-1 alfa-2) para o pedido: a UE, os vizinhos e os grandes mercados de sim racing. */
export const PAISES_PEDIDO = [
  "PT", "BR", "ES", "FR", "IT", "DE", "AT", "BE", "NL", "LU", "IE", "GB", "DK", "SE", "FI", "NO",
  "PL", "CZ", "SK", "HU", "RO", "BG", "GR", "CY", "MT", "HR", "SI", "LT", "LV", "EE", "CH",
  "TR", "UA", "US", "CA", "MX", "AR", "CL", "CO", "AU", "NZ", "JP", "KR", "CN", "AE", "SA",
] as const;

/** As que já existem (língua-país, em beta ou ativas): não se pedem. Esta é a do registo
 *  (`i18n/linguas.ts`); o site passa a da base de dados (`linguasDisponiveis`), que a volta a
 *  confirmar ao gravar. */
export const JA_EXISTEM: ReadonlySet<string> = new Set(
  REGISTO_LINGUAS.filter((l) => l.estado !== "em-preparacao").map((l) => l.codigo),
);

export type Pedido = { lingua: string; pais: string; comentario: string | null };

/** "existe" se a língua já existe nesse país; o pedido validado; ou null. */
export function lerPedidoOuExiste(
  l: unknown, p: unknown, c: unknown, existem: ReadonlySet<string> = JA_EXISTEM,
): Pedido | "existe" | null {
  if (typeof l === "string" && typeof p === "string" && existem.has(`${l}-${p}`)) return "existe";
  return lerPedido(l, p, c, existem);
}

/** O pedido validado, ou null. O comentário fica sem espaços nas pontas e até 500 caracteres. */
export function lerPedido(l: unknown, p: unknown, c: unknown, existem: ReadonlySet<string> = JA_EXISTEM): Pedido | null {
  const lingua = typeof l === "string" ? l : "";
  const pais = typeof p === "string" ? p : "";
  if (!(LINGUAS_PEDIDO as readonly string[]).includes(lingua)) return null;
  if (!(PAISES_PEDIDO as readonly string[]).includes(pais)) return null;
  if (existem.has(`${lingua}-${pais}`)) return null;
  const t = typeof c === "string" ? c.replace(/[\u0000-\u001f\u007f]/g, " ").trim() : "";
  if (t.length > 500) return null;
  return { lingua, pais, comentario: t || null };
}

/** Nome da língua e do país na língua do site (ex.: "francês (França)"). */
export function nomes(htmlLang: string) {
  const l = new Intl.DisplayNames([htmlLang], { type: "language" });
  const p = new Intl.DisplayNames([htmlLang], { type: "region" });
  return {
    // Primeira letra maiúscula na língua do site ("francês" → "Francês").
    lingua: (c: string) => {
      const n = l.of(c) ?? c;
      return n.charAt(0).toLocaleUpperCase(htmlLang) + n.slice(1);
    },
    pais: (c: string) => p.of(c) ?? c,
  };
}
