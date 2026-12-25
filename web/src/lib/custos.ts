// Custos por piloto (Super Admin, passo 2.5): leitura dos preços e contas para a página.

/** Preço escrito no formulário: "" → null (por definir); "0,02" ou "0.02" → 0.02; fora de
 *  0–1000 ou estranho → undefined (recusado). */
export function lerPreco(v: FormDataEntryValue | null): number | null | undefined {
  const t = typeof v === "string" ? v.trim().replace(",", ".") : "";
  if (t === "") return null;
  if (!/^\d{1,4}(\.\d{1,4})?$/.test(t)) return undefined;
  const n = Number(t);
  return n >= 0 && n <= 1000 ? n : undefined;
}

/** Período da página: 7, 30 ou 90 dias até hoje (UTC). */
export const PERIODOS = [7, 30, 90] as const;
export type Periodo = (typeof PERIODOS)[number];

export function periodo(v: unknown): Periodo {
  const n = Number(v);
  return (PERIODOS as readonly number[]).includes(n) ? (n as Periodo) : 30;
}

/** [desde, até] em AAAA-MM-DD (UTC), com `dias` dias incluindo hoje. */
export function intervalo(dias: number, hoje = new Date()): [string, string] {
  const ate = hoje.toISOString().slice(0, 10);
  const d = new Date(Date.UTC(hoje.getUTCFullYear(), hoje.getUTCMonth(), hoje.getUTCDate() - (dias - 1)));
  return [d.toISOString().slice(0, 10), ate];
}

/** Bytes em MB ou GB, com a vírgula do PT. */
export function tamanho(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(2).replace(".", ",")} GB`;
  return `${(bytes / 1e6).toFixed(1).replace(".", ",")} MB`;
}

/** Segundos em minutos e segundos: "45 s", "12 min 30 s", "15 min". */
export function duracao(segundos: number): string {
  const s = Math.max(0, Math.round(segundos));
  const min = Math.floor(s / 60);
  if (s === 0) return "0 min";
  return [min > 0 ? `${min} min` : "", s % 60 > 0 ? `${s % 60} s` : ""].filter(Boolean).join(" ");
}

/** Soma de custos: null só quando não se sabe nenhum. */
export function somar(partes: readonly (number | null)[]): number | null {
  const sabidas = partes.filter((p) => p !== null);
  return sabidas.length ? sabidas.reduce((t, p) => t + p, 0) : null;
}

/** Euros com 2 casas (ou "—" sem preço), à portuguesa. */
export function euros(v: number | string | null | undefined): string {
  if (v === null || v === undefined || v === "") return "—";
  const n = Number(v);
  if (!Number.isFinite(n)) return "—";
  return `${n.toFixed(n > 0 && n < 0.01 ? 4 : 2).replace(".", ",")} €`;
}
