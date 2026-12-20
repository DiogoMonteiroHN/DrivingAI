/** Progresso do piloto: o período mais recente de cada pista/carro/condição comparado com o
 *  período anterior em que andou lá. Os resumos vêm da base de dados (progress_rollups). */

export type Periodo = "week" | "month" | "year";
export const PERIODOS: Periodo[] = ["week", "month", "year"];

export type Resumo = {
  pista: string;
  carro: string;
  condicao: string;
  inicio: string; // AAAA-MM-DD (UTC)
  melhor_ms: number;
  voltas: number;
  consistencia: number | null;
};

export type Linha = {
  pista: string;
  carro: string;
  condicao: string;
  atual: Resumo;
  anterior: Resumo | null;
  /** atual − anterior (ms): negativo = mais rápido. */
  diferenca: number | null;
};

export function periodoValido(p: unknown): Periodo {
  return PERIODOS.includes(p as Periodo) ? (p as Periodo) : "week";
}

const DATA = /^\d{4}-\d{2}-\d{2}$/;

/** Agrupa por pista, carro e condição; a linha mais recente primeiro. */
export function linhasProgresso(resumos: Resumo[]): Linha[] {
  const grupos = new Map<string, Resumo[]>();
  for (const r of resumos) {
    if (!DATA.test(r.inicio) || !(r.melhor_ms > 0)) continue;
    const k = JSON.stringify([r.pista, r.carro, r.condicao]);
    grupos.set(k, [...(grupos.get(k) ?? []), r]);
  }
  const linhas: Linha[] = [];
  for (const rs of grupos.values()) {
    rs.sort((a, b) => b.inicio.localeCompare(a.inicio));
    const [atual, anterior = null] = rs;
    linhas.push({
      pista: atual.pista,
      carro: atual.carro,
      condicao: atual.condicao,
      atual,
      anterior,
      diferenca: anterior ? atual.melhor_ms - anterior.melhor_ms : null,
    });
  }
  return linhas.sort((a, b) => b.atual.inicio.localeCompare(a.atual.inicio) || a.pista.localeCompare(b.pista));
}

/** O início do período escrito para o piloto (datas em UTC, como na base de dados). */
export function nomePeriodo(p: Periodo, inicio: string, locale: string, semana: string): string {
  const d = new Date(`${inicio}T00:00:00Z`);
  if (Number.isNaN(d.getTime())) return inicio;
  if (p === "year") return String(d.getUTCFullYear());
  if (p === "month") return new Intl.DateTimeFormat(locale, { month: "long", year: "numeric", timeZone: "UTC" }).format(d);
  return semana.replace("{data}", new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" }).format(d));
}
