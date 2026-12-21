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

// --- No site (4.10): só as publicadas (com autorização e revistas pelo Super Admin). ---

/** No site, os números só com a pista, a condição e os dois tempos (o que a Política diz). */
export type MelhoriaPublica = { pista: string; condicao: string; antes_ms: number; agora_ms: number };
export type AvaliacaoPublica = { nome_publico: string; estrelas: number; frase: string | null; melhoria: MelhoriaPublica | null; mes: string };
export type ResumoAvaliacoes = { total: number; media: number | null; publicadas: number };
export type EstadoSite = "nao" | "por_rever" | "publicada" | "recusada";

function lerMelhoria(v: unknown): MelhoriaPublica | null {
  if (!v || typeof v !== "object") return null;
  const m = v as Record<string, unknown>;
  return typeof m.pista === "string" && typeof m.condicao === "string"
    && Number.isInteger(m.antes_ms) && Number.isInteger(m.agora_ms) && (m.agora_ms as number) > 0
    && (m.agora_ms as number) < (m.antes_ms as number)
    ? { pista: m.pista, condicao: m.condicao, antes_ms: m.antes_ms as number, agora_ms: m.agora_ms as number }
    : null;
}

/** A resposta de avaliacoes_publicas(), validada: linhas com outra forma ficam de fora. */
export function lerAvaliacoesPublicas(v: unknown): AvaliacaoPublica[] {
  if (!Array.isArray(v)) return [];
  return v.flatMap((x) => {
    if (!x || typeof x !== "object") return [];
    const o = x as Record<string, unknown>;
    if (typeof o.nome_publico !== "string" || !Number.isInteger(o.estrelas) || (o.estrelas as number) < 1
      || (o.estrelas as number) > 5 || typeof o.mes !== "string" || !/^\d{4}-\d{2}-01$/.test(o.mes)) return [];
    return [{ nome_publico: o.nome_publico, estrelas: o.estrelas as number, frase: typeof o.frase === "string" ? o.frase : null,
      melhoria: lerMelhoria(o.melhoria), mes: o.mes }];
  });
}

/** A resposta de avaliacoes_resumo() (uma linha), validada. */
export function lerResumoAvaliacoes(v: unknown): ResumoAvaliacoes | null {
  const o = (Array.isArray(v) ? v[0] : null) as Record<string, unknown> | null;
  if (!o || typeof o !== "object") return null;
  const total = Number(o.total);
  const publicadas = Number(o.publicadas);
  const media = o.media === null ? null : Number(o.media);
  if (!Number.isSafeInteger(total) || total < 0 || !Number.isSafeInteger(publicadas) || publicadas < 0) return null;
  if (media !== null && !(media >= 1 && media <= 5)) return null;
  return { total, media, publicadas };
}

export function lerEstadoSite(v: unknown): EstadoSite | null {
  return v === "nao" || v === "por_rever" || v === "publicada" || v === "recusada" ? v : null;
}
