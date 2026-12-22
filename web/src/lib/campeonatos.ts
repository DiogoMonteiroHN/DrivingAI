// Campeonatos por país e entre países (passo 4.8, PLANO §4.22). Funções puras (testadas no
// Node): a página e o Super Admin usam-nas; a base de dados volta a validar tudo.

import type { Nivel } from "./licenca.ts";

export type Campeonato = {
  id: number;
  nome: string;
  jogo: string;
  carro: string;
  paises: string[];
  nivel: string | null;
  seguranca_minima: number | null;
  pontos: number[];
  pilotos_por_pais: number;
  /** Código da região (lista oficial, `regioes`) num campeonato regional; null nos outros. */
  regiao: string | null;
};

/** Uma região da lista oficial (distritos de PT, províncias de ES, estados do BR). */
export type Regiao = { pais: string; codigo: string; nome: string };

/** Menos participantes do que isto num campeonato regional: cada um só se vê a si. */
export const MINIMO_REGIONAL = 5;

export type Ronda = {
  campeonato_id: number;
  numero: number;
  pista: string;
  condicao: string;
  inicio: string;
  fim: string;
  tempo_minimo_ms: number;
};

export type LinhaCampeonato = {
  posicao: number | null;
  nome_publico: string;
  pais: string;
  pontos: number;
  rondas: number;
  vitorias: number;
  eu: boolean;
  /** Só na linha do próprio: está fora das rondas abertas ("seguranca" ou "morada"). */
  fora: "seguranca" | "morada" | null;
  total: number;
};

export type LinhaPais = { posicao: number; pais: string; pontos: number; pilotos: number };

export type LinhaRonda = { posicao: number; nome_publico: string; pais: string; melhor_ms: number; pontos: number; eu: boolean };

export type EstadoCampeonato = "por-comecar" | "a-decorrer" | "acabado" | "sem-calendario";

/** Em que fase está o campeonato, pelo calendário. */
export function estadoCampeonato(rondas: readonly Ronda[], agora: Date): EstadoCampeonato {
  if (rondas.length === 0) return "sem-calendario";
  const t = agora.getTime();
  if (rondas.every((r) => Date.parse(r.inicio) > t)) return "por-comecar";
  if (rondas.every((r) => Date.parse(r.fim) <= t)) return "acabado";
  return "a-decorrer";
}

/** Motivos que `entrar_campeonato` devolve. */
export const MOTIVOS_ENTRAR = ["ok", "fechado", "pais", "regiao", "regiao_recente", "nivel", "perfil"] as const;
export type MotivoEntrar = (typeof MOTIVOS_ENTRAR)[number];
export function lerMotivo(v: unknown): MotivoEntrar | null {
  return typeof v === "string" && (MOTIVOS_ENTRAR as readonly string[]).includes(v) ? (v as MotivoEntrar) : null;
}

/** Pontos escritos pelo Super Admin ("25, 18, 15"): 1 a 50 inteiros de 0 a 1000, ou null. */
export function lerPontos(v: unknown): number[] | null {
  if (typeof v !== "string") return null;
  const partes = v.split(/[\s,;]+/).filter(Boolean);
  if (partes.length < 1 || partes.length > 50) return null;
  const n = partes.map((p) => (/^\d{1,4}$/.test(p) ? Number(p) : NaN));
  return n.every((x) => Number.isInteger(x) && x >= 0 && x <= 1000) ? n : null;
}

/** Países escritos pelo Super Admin ("PT, ES"): 1 a 30 códigos de 2 letras, sem repetir. */
export function lerPaises(v: unknown): string[] | null {
  if (typeof v !== "string") return null;
  const partes = [...new Set(v.toUpperCase().split(/[\s,;]+/).filter(Boolean))];
  if (partes.length < 1 || partes.length > 30 || !partes.every((p) => /^[A-Z]{2}$/.test(p))) return null;
  return partes.sort();
}

type Campo = string;
type Res<T> = { ok: true; valores: T } | { ok: false; campo: Campo };

/** Formulário "novo campeonato". */
export function validarCampeonato(v: Record<string, unknown>, niveis: readonly Nivel[]): Res<{
  nome: string; jogo: string; carro: string; paises: string[]; nivel: Nivel | null;
  seguranca_minima: number | null; pontos: number[]; pilotos_por_pais: number;
}> {
  const nome = typeof v.nome === "string" ? v.nome.trim() : "";
  if (nome.length < 3 || nome.length > 80) return { ok: false, campo: "nome" };
  if (v.jogo !== "f1-25") return { ok: false, campo: "jogo" };
  const carro = typeof v.carro === "string" ? v.carro.trim() : "";
  if (carro.length < 1 || carro.length > 60) return { ok: false, campo: "carro" };
  const paises = lerPaises(v.paises);
  if (!paises) return { ok: false, campo: "paises" };
  let nivel: Nivel | null = null;
  if (typeof v.nivel === "string" && v.nivel !== "") {
    if (!(niveis as readonly string[]).includes(v.nivel)) return { ok: false, campo: "nivel" };
    nivel = v.nivel as Nivel;
  }
  let seguranca_minima: number | null = null;
  if (typeof v.seguranca_minima === "string" && v.seguranca_minima.trim() !== "") {
    const s = Number(v.seguranca_minima.trim());
    if (!Number.isInteger(s) || s < 0 || s > 100) return { ok: false, campo: "seguranca_minima" };
    seguranca_minima = s;
  }
  const pontos = lerPontos(v.pontos);
  if (!pontos) return { ok: false, campo: "pontos" };
  const n = Number(typeof v.pilotos_por_pais === "string" ? v.pilotos_por_pais.trim() : NaN);
  if (!Number.isInteger(n) || n < 1 || n > 20) return { ok: false, campo: "pilotos_por_pais" };
  return { ok: true, valores: { nome, jogo: "f1-25", carro, paises, nivel, seguranca_minima, pontos, pilotos_por_pais: n } };
}

/** Região escolhida no formulário do Super Admin ("PT:03"), que tem de ser do único país do
 *  campeonato. Vazio = campeonato sem região (devolve null); errado = "erro". */
export function lerRegiao(v: unknown, paises: readonly string[]): { pais: string; codigo: string } | null | "erro" {
  if (v === null || v === undefined || v === "") return null;
  if (typeof v !== "string") return "erro";
  const m = /^([A-Z]{2}):([A-Z0-9]{1,3})$/.exec(v);
  if (!m || paises.length !== 1 || paises[0] !== m[1]) return "erro";
  return { pais: m[1], codigo: m[2] };
}

/** Data e hora do formulário (input datetime-local), lida como UTC. */
export function lerDataUtc(v: unknown): Date | null {
  if (typeof v !== "string" || !/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/.test(v)) return null;
  const d = new Date(`${v}:00Z`);
  return Number.isNaN(d.getTime()) || d.toISOString().slice(0, 16) !== v ? null : d;
}

/** Formulário "ronda": no futuro, até 31 dias, tempo mínimo em segundos. */
export function validarRonda(v: Record<string, unknown>, agora: Date): Res<{
  numero: number; pista: string; condicao: string; inicio: Date; fim: Date; tempo_minimo_ms: number;
}> {
  const numero = Number(v.numero);
  if (!Number.isInteger(numero) || numero < 1 || numero > 50) return { ok: false, campo: "numero" };
  const pista = typeof v.pista === "string" ? v.pista.trim() : "";
  if (!/^pista:\d{1,5}$/.test(pista)) return { ok: false, campo: "pista" };
  const condicao = v.condicao;
  if (typeof condicao !== "string" || !["seco", "seco-quente", "chuva-fraca", "chuva-forte"].includes(condicao)) return { ok: false, campo: "condicao" };
  const inicio = lerDataUtc(v.inicio);
  if (!inicio || inicio.getTime() <= agora.getTime()) return { ok: false, campo: "inicio" };
  const fim = lerDataUtc(v.fim);
  if (!fim || fim <= inicio || fim.getTime() - inicio.getTime() > 31 * 86_400_000) return { ok: false, campo: "fim" };
  const s = typeof v.tempo_minimo === "string" ? Number(v.tempo_minimo.trim().replace(",", ".")) : NaN;
  if (!Number.isFinite(s) || s < 10 || s > 3600) return { ok: false, campo: "tempo_minimo" };
  return { ok: true, valores: { numero, pista, condicao, inicio, fim, tempo_minimo_ms: Math.round(s * 1000) } };
}
