// Convites (passo 4.3, PLANO §7D): cada piloto tem um código; o link leva ao registo com ele.
// Sem cookies: o código segue no caminho (/<língua>/registo/<código>) até a conta estar criada.

/** Formato do código (o mesmo que a base de dados aceita). */
export const CODIGO_CONVITE = /^[0-9a-f]{10}$/;

/** O código, se for válido; null em qualquer outro caso. */
export function codigoConvite(v: unknown): string | null {
  return typeof v === "string" && CODIGO_CONVITE.test(v) ? v : null;
}

function origem(site: string | undefined): string {
  try {
    if (site) return new URL(site).origin;
  } catch {
    /* fica o de omissão */
  }
  return "https://lapsmate.vercel.app";
}

/** Link de convite para copiar e partilhar (com UTM para se saber de onde vêm os registos). */
export function linkConvite(site: string | undefined, lang: string, codigo: string): string {
  const u = new URL(`/${lang}/registo/${codigo}`, origem(site));
  u.searchParams.set("utm_source", "convite");
  u.searchParams.set("utm_medium", "partilha");
  return u.toString();
}

/** O mesmo link, curto e sem UTM, para escrever num cartão (sem "https://"). */
export function linkConviteCurto(site: string | undefined, lang: string, codigo: string): string {
  return `${new URL(origem(site)).host}/${lang}/registo/${codigo}`;
}
