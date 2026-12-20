// Gestão da equipa (passo 4.4): erros das funções da base de dados → chave de mensagem.

export const ERROS_EQUIPA = ["plano", "ja_tem", "sem_equipa", "muitos", "convite", "ja_membro", "cheia", "nome",
  "confirmar", "planoDono", "falhou"] as const;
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
