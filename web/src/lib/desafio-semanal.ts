// Desafio semanal da comunidade (passo 4.9, PLANO §4.23). Funções puras (testadas no Node):
// a página e o Super Admin usam-nas; a base de dados volta a validar tudo.

import type { Nivel } from "./licenca.ts";

export type DesafioSemanal = {
  id: number;
  /** Segunda-feira em que começa (AAAA-MM-DD, UTC). */
  semana: string;
  jogo: string;
  pista: string;
  carro: string;
  condicao: string;
  tempo_minimo_ms: number;
};

export type LinhaClassificacao = {
  posicao: number;
  nome_publico: string;
  melhor_ms: number;
  voltas: number;
  melhoria_ms: number;
  pais: string | null;
  nivel: string | null;
  eu: boolean;
  total: number;
};

export const CONDICOES_DESAFIO = ["seco", "seco-quente", "chuva-fraca", "chuva-forte"] as const;
export const JOGOS_DESAFIO = ["f1-25"] as const;

const DIA = 86_400_000;

/** A data (AAAA-MM-DD) é uma segunda-feira válida? */
export function eSegunda(s: unknown): s is string {
  if (typeof s !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(s)) return false;
  const d = new Date(`${s}T00:00:00Z`);
  return !Number.isNaN(d.getTime()) && d.toISOString().slice(0, 10) === s && d.getUTCDay() === 1;
}

/** Início e fim (exclusivo) da semana do desafio, em UTC. */
export function janela(semana: string): { inicio: Date; fim: Date } {
  const inicio = new Date(`${semana}T00:00:00Z`);
  return { inicio, fim: new Date(inicio.getTime() + 7 * DIA) };
}

/** Segunda-feira da semana de uma data (UTC). */
export function segundaDe(d: Date): string {
  const dia = (d.getUTCDay() + 6) % 7; // segunda = 0
  return new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate()) - dia * DIA).toISOString().slice(0, 10);
}

/** Filtro de país do endereço (?pais=PT): duas letras, ou null. */
export function lerPais(v: unknown): string | null {
  return typeof v === "string" && /^[A-Za-z]{2}$/.test(v) ? v.toUpperCase() : null;
}

/** Filtro de nível do endereço (?nivel=nacional): um dos níveis da licença (NIVEIS, de
 *  licenca.ts, passados aqui para os testes correrem sem o resto), ou null. */
export function lerNivel(v: unknown, niveis: readonly Nivel[]): Nivel | null {
  return typeof v === "string" && (niveis as readonly string[]).includes(v) ? (v as Nivel) : null;
}

/** Quem mais melhorou durante a semana (melhoria > 0), ou null. Empate: o mais bem
 *  classificado. */
export function maiorMelhoria(linhas: readonly LinhaClassificacao[]): LinhaClassificacao | null {
  let m: LinhaClassificacao | null = null;
  for (const l of linhas) {
    if (l.melhoria_ms <= 0) continue;
    if (!m || l.melhoria_ms > m.melhoria_ms || (l.melhoria_ms === m.melhoria_ms && l.posicao < m.posicao)) m = l;
  }
  return m;
}

/** Valida o formulário do Super Admin. Devolve os valores ou o primeiro campo errado. */
export function validarDesafio(
  v: Record<string, unknown>,
  agora: Date,
): { ok: true; valores: { semana: string; jogo: string; pista: string; carro: string; condicao: string; tempo_minimo_ms: number } } | { ok: false; campo: string } {
  const semana = v.semana;
  if (!eSegunda(semana)) return { ok: false, campo: "semana" };
  if (janela(semana).inicio.getTime() <= agora.getTime()) return { ok: false, campo: "semana" };
  const jogo = v.jogo;
  if (typeof jogo !== "string" || !(JOGOS_DESAFIO as readonly string[]).includes(jogo)) return { ok: false, campo: "jogo" };
  const pista = typeof v.pista === "string" ? v.pista.trim() : "";
  if (!/^pista:\d{1,5}$/.test(pista)) return { ok: false, campo: "pista" };
  const carro = typeof v.carro === "string" ? v.carro.trim() : "";
  if (carro.length < 1 || carro.length > 60) return { ok: false, campo: "carro" };
  const condicao = v.condicao;
  if (typeof condicao !== "string" || !(CONDICOES_DESAFIO as readonly string[]).includes(condicao)) return { ok: false, campo: "condicao" };
  // Tempo mínimo em segundos no formulário (ex.: "100" ou "100,5").
  const s = typeof v.tempo_minimo === "string" ? Number(v.tempo_minimo.trim().replace(",", ".")) : NaN;
  if (!Number.isFinite(s) || s < 10 || s > 3600) return { ok: false, campo: "tempo_minimo" };
  return { ok: true, valores: { semana, jogo, pista, carro, condicao, tempo_minimo_ms: Math.round(s * 1000) } };
}
