// Preços dos planos (Super Admin → Preços e métodos; tabela precos_planos) e métodos de
// pagamento por país. Só dados e contas: lido pelos testes (node --test) e pelo servidor.

export const METODOS = ["cartao", "multibanco", "mbway"] as const;
export const FORNECEDORES = ["ifthenpay", "eupago"] as const;
export type Metodo = (typeof METODOS)[number];

/** "14,99" / "14.99" / "15" → 1499 cêntimos; null se não é um valor entre 1 € e 100 000 €. */
export function centimos(texto: string): number | null {
  const t = texto.trim().replace(/\s|€/g, "");
  const m = /^(\d{1,6})(?:[,.](\d{1,2}))?$/.exec(t);
  if (!m) return null;
  const v = Number(m[1]) * 100 + Number((m[2] ?? "0").padEnd(2, "0"));
  return v >= 100 && v <= 10_000_000 ? v : null;
}

export type PrecoPublico = { plano: "pro" | "equipa"; periodo: "mensal" | "anual"; valor_cents: number; moeda: string };

/** Linhas de `precos_publicos()` que servem (o resto ignora-se). */
export function lerPrecosPublicos(dados: unknown): PrecoPublico[] {
  if (!Array.isArray(dados)) return [];
  return dados.flatMap((x) => {
    const l = x && typeof x === "object" ? x as Record<string, unknown> : {};
    const ok = (l.plano === "pro" || l.plano === "equipa") && (l.periodo === "mensal" || l.periodo === "anual")
      && Number.isInteger(l.valor_cents) && (l.valor_cents as number) > 0 && l.moeda === "EUR";
    return ok ? [l as PrecoPublico] : [];
  });
}
