// Biblioteca de setups (passo 2.8): filtros da página pública.

export const CONDICOES = ["seco", "chuva-fraca", "chuva-forte"] as const;
export const TIPOS = ["qualificacao", "corrida"] as const;
export const ORDENS = ["tempo", "avaliacao", "copias"] as const;

export type Filtros = {
  pista: string | null;
  condicao: (typeof CONDICOES)[number] | null;
  tipo: (typeof TIPOS)[number] | null;
  ordem: (typeof ORDENS)[number];
};

const um = <T extends string>(v: unknown, lista: readonly T[]): T | null =>
  typeof v === "string" && (lista as readonly string[]).includes(v) ? (v as T) : null;

/** Filtros do endereço, validados (o que não serve fica sem filtro). */
export function lerFiltros(q: Record<string, string | string[] | undefined>): Filtros {
  const p = typeof q.pista === "string" && /^\d{1,3}$/.test(q.pista) ? `pista:${Number(q.pista)}` : null;
  return {
    pista: p,
    condicao: um(q.condicao, CONDICOES),
    tipo: um(q.tipo, TIPOS),
    ordem: um(q.ordem, ORDENS) ?? "tempo",
  };
}

/** Valores de um setup para mostrar: [nome, valor] e [nome, [[sub, valor]]], por ordem. */
export function linhasDoSetup(v: unknown): [string, number | boolean | [string, number | boolean][]][] {
  if (!v || typeof v !== "object" || Array.isArray(v)) return [];
  const folha = (x: unknown): x is number | boolean => typeof x === "number" || typeof x === "boolean";
  const out: [string, number | boolean | [string, number | boolean][]][] = [];
  for (const [k, x] of Object.entries(v as Record<string, unknown>)) {
    if (folha(x)) out.push([k, x]);
    else if (x && typeof x === "object" && !Array.isArray(x)) {
      out.push([k, Object.entries(x as Record<string, unknown>).filter((e): e is [string, number | boolean] => folha(e[1]))]);
    }
  }
  return out;
}
