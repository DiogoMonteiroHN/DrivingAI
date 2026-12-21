// Gestão da equipa (passo 4.4): erros das funções da base de dados → chave de mensagem.

export const ERROS_EQUIPA = ["plano", "ja_tem", "sem_equipa", "muitos", "convite", "ja_membro", "cheia", "nome",
  "confirmar", "planoDono", "falhou", "lugaresMembros", "lugaresPagamento", "lugaresPendente", "lugaresCartao",
  "lugaresPreparacao", "lugaresPreco", "lugaresSubscricao", "lugaresMuitos", "lugaresConfirmar", "lugaresEmCurso", "lugaresEmTeste"] as const;
export type ErroEquipa = (typeof ERROS_EQUIPA)[number];

/** A função levanta exceções com o nome do erro na mensagem (P0001) ou 22023 (nome). */
export function erroEquipa(e: { code?: string; message?: string } | null): ErroEquipa {
  if (!e) return "falhou";
  if (e.code === "22023") return "nome";
  const m = (e.message ?? "").trim();
  return e.code === "P0001" && (ERROS_EQUIPA as readonly string[]).includes(m) ? m as ErroEquipa : "falhou";
}

export function erroValido(v: unknown): ErroEquipa | null {
  return typeof v === "string" && (ERROS_EQUIPA as readonly string[]).includes(v) ? v as ErroEquipa : null;
}

/** Link do convite para enviar a um colega. */
export function linkConviteEquipa(site: string | undefined, lang: string, codigo: string): string {
  let base = "https://lapsmate.vercel.app";
  try {
    if (site) base = new URL(site).origin;
  } catch {
    /* fica o de omissão */
  }
  return `${base}/${lang}/equipa/${codigo}`;
}

/** Lugares do Equipa (4.4): incluídos no plano e máximo (iguais a supabase/functions/_shared/stripe.ts). */
export const LUGARES_INCLUIDOS = 3;
export const LUGARES_MAX = 20;

const ERROS_LUGARES: Record<string, ErroEquipa> = {
  membros: "lugaresMembros", sem_plano: "plano", pagamento: "lugaresPagamento", pendente: "lugaresPendente",
  cartao: "lugaresCartao", em_preparacao: "lugaresPreparacao", preco_mudou: "lugaresPreco",
  subscricao: "lugaresSubscricao", muitas: "lugaresMuitos", em_curso: "lugaresEmCurso", em_teste: "lugaresEmTeste",
};

/** Resposta da função `pagamentos` a {acao: "lugares"} → mensagem da página (ok ou erro). */
export function resultadoLugares(r: { status: number; corpo: Record<string, unknown> | null }):
  { ok: "lugares" | "lugaresPendente" | "lugaresIgual" } | { erro: ErroEquipa } {
  if (r.status === 200 && r.corpo?.ok === true) {
    if (r.corpo.mudou === false) return { ok: "lugaresIgual" };
    return { ok: r.corpo.pendente === true ? "lugaresPendente" : "lugares" };
  }
  const e = typeof r.corpo?.erro === "string" ? r.corpo.erro : "";
  return { erro: Object.hasOwn(ERROS_LUGARES, e) ? ERROS_LUGARES[e] : "falhou" };
}

/** Lê o número de lugares pedido no formulário (inteiro entre os incluídos e o máximo). */
export function lugaresDoFormulario(v: unknown): number | null {
  if (typeof v !== "string" || !/^\d{1,2}$/.test(v)) return null;
  const n = Number(v);
  return n >= LUGARES_INCLUIDOS && n <= LUGARES_MAX ? n : null;
}

/** Moeda (EUR…) e IVA (inclusive, exclusive, nd) do preço que o dono viu, ou null. */
export function moedaDoFormulario(v: unknown): string | null {
  return typeof v === "string" && /^[A-Z]{3}$/.test(v) ? v : null;
}
export function impostosDoFormulario(v: unknown): string | null {
  return v === "inclusive" || v === "exclusive" || v === "nd" ? v : null;
}

/** Preço de um lugar extra em cêntimos (como veio da função), ou null. */
export function valorDoFormulario(v: unknown): number | null {
  return typeof v === "string" && /^\d{1,9}$/.test(v) ? Number(v) : null;
}
