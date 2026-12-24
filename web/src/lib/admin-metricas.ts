// Super Admin → Métricas: o que a função admin_metricas() devolve e como se lê. Só números
// reais; o que não existe fica null e a página mostra "sem dados" (nunca 0 inventado nem
// projeções).

export type PontoDia = { dia: string; n: number };
export type PontoSemana = { semana: string; n: number };
export type AtividadeSemana = { semana: string; ativos: number; sessoes: number; voltas: number };
export type SubscricaoGrupo = { estado: string; plano: string; periodo: string | null; n: number };

export type Metricas = {
  gerado_em: string;
  utilizadores: { total: number; por_dia: PontoDia[]; por_semana: PontoSemana[] };
  atividade: {
    ativos_7_dias: number; ativos_30_dias: number; sessoes_total: number; voltas_total: number;
    por_semana: AtividadeSemana[];
  };
  subscricoes: { por_estado: SubscricaoGrupo[]; a_cancelar_no_fim: number; canceladas: number };
  beta: { por_estado: Record<string, number>; passaram: number; convertidos: number };
  receita: null;
  custos_30_dias: {
    bytes_voltas: number; caracteres_voz: number;
    eur_armazenamento_mes: number | string | null; eur_voz: number | string | null;
  };
  /** Conversa por voz, este mês (já com o reservado). Sem a migração 059000 não vem. */
  chamadas_mes?: { segundos: number; eur: number; chamadas: number; teto_segundos: number; teto_eur: number };
  saude: { relatorios_erro_7_dias: number; anomalias_pagamento_abertas: number; eventos_stripe_7_dias: Record<string, number> };
};

const num = (v: unknown) => (typeof v === "number" && Number.isFinite(v) ? v : Number(v) || 0);

/** Uma série sem nenhum valor acima de 0 não tem dados para mostrar. */
export const temDados = (valores: readonly number[]) => valores.some((v) => num(v) > 0);

/** Taxa de conversão em %, só quando há base (senão null = "sem dados"). */
export function taxa(parte: number, base: number): number | null {
  if (!Number.isFinite(base) || base <= 0 || !Number.isFinite(parte) || parte < 0) return null;
  return Math.round((parte / base) * 1000) / 10;
}

/** Altura de cada barra (0–100) relativa à maior da série. */
export function alturas(valores: readonly number[]): number[] {
  const max = Math.max(0, ...valores.map(num));
  return valores.map((v) => (max > 0 ? Math.round((num(v) / max) * 100) : 0));
}

/** Soma das subscrições por estado (todas as combinações de plano e período). */
export function porEstado(grupos: readonly SubscricaoGrupo[]): Record<string, number> {
  const r: Record<string, number> = {};
  for (const g of grupos) r[g.estado] = (r[g.estado] ?? 0) + num(g.n);
  return r;
}

/** Soma dos custos estimados; null quando falta algum preço (nunca um total só com parte). */
export function custoTotal(c: Metricas["custos_30_dias"]): number | null {
  const a = c.eur_armazenamento_mes;
  const v = c.eur_voz;
  if (a === null || a === undefined || v === null || v === undefined) return null;
  return Math.round((Number(a) + Number(v)) * 100) / 100;
}

/** Dia AAAA-MM-DD → "21/12" (curto, para as barras). */
export const diaCurto = (d: string) => (/^\d{4}-\d{2}-\d{2}$/.test(d) ? `${d.slice(8, 10)}/${d.slice(5, 7)}` : d);
