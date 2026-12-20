// Avaliação após 30 dias (passo 4.10, PLANO §4.26). Funções puras (testadas no Node).

export type Melhoria = { jogo?: string; pista: string; carro: string; condicao: string; antes_ms: number; agora_ms: number };
export type MinhaAvaliacao = {
  pode: boolean;
  pedir: boolean;
  melhoria: Melhoria | null;
  avaliacao: { estrelas: number; frase: string | null; mostrar_no_site: boolean; atualizado_em: string } | null;
};

/** Lê o formulário: estrelas 1–5 (obrigatórias), frase até 500 caracteres (opcional) e a
 *  caixa "mostrar no site" (desligada se não vier). null se as estrelas ou a frase não servem. */
export function lerAvaliacao(estrelas: unknown, frase: unknown, mostrar: unknown): { estrelas: number; frase: string | null; mostrar: boolean } | null {
  const e = typeof estrelas === "string" && /^[1-5]$/.test(estrelas) ? Number(estrelas) : null;
  if (e === null) return null;
  const f = typeof frase === "string" ? frase.trim() : "";
  if (f.length > 500) return null;
  return { estrelas: e, frase: f === "" ? null : f, mostrar: mostrar === "1" };
}

/** A resposta de minha_avaliacao(), validada (null se não tiver a forma esperada). */
export function lerMinhaAvaliacao(v: unknown): MinhaAvaliacao | null {
  if (!v || typeof v !== "object") return null;
  const o = v as Record<string, unknown>;
  if (typeof o.pode !== "boolean" || typeof o.pedir !== "boolean") return null;
  const m = o.melhoria as Record<string, unknown> | null;
  const melhoria = m && typeof m === "object" && typeof m.pista === "string" && typeof m.carro === "string"
    && typeof m.condicao === "string" && Number.isInteger(m.antes_ms) && Number.isInteger(m.agora_ms)
    && (m.agora_ms as number) < (m.antes_ms as number)
    ? (m as unknown as Melhoria) : null;
  const a = o.avaliacao as Record<string, unknown> | null;
  const avaliacao = a && typeof a === "object" && Number.isInteger(a.estrelas)
    ? { estrelas: a.estrelas as number, frase: typeof a.frase === "string" ? a.frase : null,
        mostrar_no_site: a.mostrar_no_site === true, atualizado_em: String(a.atualizado_em ?? "") }
    : null;
  return { pode: o.pode, pedir: o.pedir, melhoria, avaliacao };
}
