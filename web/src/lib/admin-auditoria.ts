// Super Admin → Auditoria: filtros vindos do endereço (validados antes de irem para a base de
// dados) e mostrar o antes/depois de cada alteração. Os nomes das áreas e das ações estão nos
// dicionários (`adminAuditoria.areas` / `adminAuditoria.acoes`).

/** Áreas que a base de dados regista (o mesmo nome que admin_auditoria.area). */
export const AREAS = [
  "linguas", "paises", "desafios", "campeonatos", "campeonato_rondas", "beta", "beta_feedback", "empresa",
  "voz", "voz_modelo", "ia", "chamada", "custos", "pagamentos", "avaliacoes", "super_admins", "utilizadores", "recompensas",
  "precos", "metodos_pagamento", "fornecedores_pagamento", "programas_faturacao", "extras",
] as const;
export type Area = (typeof AREAS)[number];

export const ACOES = ["criar", "mudar", "apagar", "notas_pais", "pesquisar_utilizadores", "ver_utilizador"] as const;
export type Acao = (typeof ACOES)[number];

export type Filtros = {
  area: Area | null;
  acao: Acao | null;
  desde: string | null;
  ate: string | null;
  soMeu: boolean;
  antesDe: number | null;
};

const um = (v: unknown): string | undefined => (typeof v === "string" ? v : Array.isArray(v) && typeof v[0] === "string" ? v[0] : undefined);

/** AAAA-MM-DD válido (data que existe) ou null. */
export function data(v: unknown): string | null {
  const t = um(v);
  if (!t || !/^\d{4}-\d{2}-\d{2}$/.test(t)) return null;
  const d = new Date(`${t}T00:00:00Z`);
  return !Number.isNaN(d.getTime()) && d.toISOString().slice(0, 10) === t ? t : null;
}

/** Filtros da página a partir do endereço: o que não for válido é ignorado. */
export function lerFiltros(q: Record<string, unknown>): Filtros {
  const area = um(q.area);
  const acao = um(q.acao);
  const antes = um(q.antes);
  let desde = data(q.desde);
  let ate = data(q.ate);
  if (desde && ate && ate < desde) [desde, ate] = [ate, desde];
  return {
    area: (AREAS as readonly string[]).includes(area ?? "") ? (area as Area) : null,
    acao: (ACOES as readonly string[]).includes(acao ?? "") ? (acao as Acao) : null,
    desde,
    ate,
    soMeu: um(q.meu) === "1",
    antesDe: antes && /^[1-9]\d{0,17}$/.test(antes) ? Number(antes) : null,
  };
}

/** Argumentos da função admin_auditoria_lista. */
export function argumentos(f: Filtros, limite: number) {
  return {
    p_area: f.area, p_acao: f.acao, p_desde: f.desde, p_ate: f.ate, p_so_meu: f.soMeu, p_antes_de: f.antesDe, p_limite: limite,
  };
}

/** Endereço com os filtros (para os links: a página seguinte, limpar…). */
export function consulta(f: Filtros, mudar: Partial<Filtros> = {}): string {
  const g = { ...f, ...mudar };
  const p = new URLSearchParams();
  if (g.area) p.set("area", g.area);
  if (g.acao) p.set("acao", g.acao);
  if (g.desde) p.set("desde", g.desde);
  if (g.ate) p.set("ate", g.ate);
  if (g.soMeu) p.set("meu", "1");
  if (g.antesDe) p.set("antes", String(g.antesDe));
  const s = p.toString();
  return s ? `?${s}` : "";
}

/** Um valor do antes/depois em texto curto. null → "—"; listas e objetos em JSON. */
export function valor(v: unknown, vazio = "—"): string {
  if (v === null || v === undefined) return vazio;
  if (typeof v === "string") return v === "" ? "«»" : v;
  if (typeof v === "number" || typeof v === "boolean") return String(v);
  return JSON.stringify(v);
}

export type Mudanca = { campo: string; antes: string; depois: string };

/** Campos que mudaram, por ordem alfabética, com o antes e o depois em texto. */
export function mudancas(antes: unknown, depois: unknown, vazio = "—"): Mudanca[] {
  const obj = (o: unknown): Record<string, unknown> => (o && typeof o === "object" && !Array.isArray(o) ? (o as Record<string, unknown>) : {});
  const a = obj(antes);
  const d = obj(depois);
  const campos = [...new Set([...Object.keys(a), ...Object.keys(d)])].sort();
  return campos.map((campo) => ({
    campo,
    antes: campo in a ? valor(a[campo], vazio) : vazio,
    depois: campo in d ? valor(d[campo], vazio) : vazio,
  }));
}
