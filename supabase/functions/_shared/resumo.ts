// Resumo de cada sessão para a licença (passo 2.4, parte 2; PLANO §4.11).
//
// A app manda, no fim de cada sessão gravada, só contagens (nunca telemetria): km, contactos,
// penalizações, saídas de pista… O servidor valida o resumo contra a sessão que já tem
// (dona, tipo, voltas, idade), guarda-o uma só vez e passa-o a eventos que nunca se apagam
// (apagar a sessão não apaga o que lá aconteceu). A licença recalcula-se a partir daí.
//
// ⚠️ Os números (mínimos, limites, pesos) são PROPOSTA, como em licenca.ts: afinar no beta.
// ⚠️ A licença diz "a partir das sessões gravadas e declaradas": tirando o tipo da sessão e
//    as voltas (que o servidor tem), as contagens vêm da app do piloto. Não a apresentar
//    como verificada. Com o limite diário, o máximo são ~3 corridas limpas (30 pontos) por dia.
// ⚠️ O dia do limite é o dia UTC em que o resumo chega (não a hora local nem o dia da sessão).
// ⚠️ Mudar PONTOS ou MAX_POSITIVOS_DIA muda todas as licenças no recálculo seguinte; os
//    eventos de cada resumo ficam com as regras do dia em que foi enviado.

import { acumular, type Estado, type Evento, nivel, type Nivel, PONTOS, seguranca } from "./licenca.ts";

export const TIPOS_CORRIDA = ["corrida", "sprint"] as const;

/** O que a app manda (só contagens). O tipo de sessão e as voltas vêm da base de dados. */
export interface Resumo {
  km: number;
  incidentes: number;
  contactos: number;
  saidas_pista: number;
  acidentes_causados: number;
  penalizacoes: number;
  voltas_apagadas: number;
  adversarios: number;
  terminou: boolean;
}

/** O que a base de dados sabe da sessão (não vem da app). */
export interface Sessao {
  tipo: string;
  /** Voltas válidas com tempo plausível (≥ 20 s) gravadas no servidor. */
  voltas_validas: number;
  /** Todas as voltas gravadas no servidor (válidas ou não). */
  voltas_total: number;
}

/** km por volta no máximo (a pista mais longa dos jogos ronda os 21 km; com folga). */
export const MAX_KM_POR_VOLTA = 26;

/** O resumo bate com o que o servidor tem? (km que as voltas gravadas não explicam não
 *  contam: uma "corrida" falsa de 2000 km lavava a segurança.) */
export function coerente(r: Resumo, s: Sessao): boolean {
  if (r.km > s.voltas_total * MAX_KM_POR_VOLTA) return false;
  if ((TIPOS_CORRIDA as readonly string[]).includes(s.tipo) && s.voltas_total < 1) return false;
  return true;
}

const MAX_KM = 2_000;
const MAX_CONTAGEM = 500;

const inteiro = (v: unknown, max: number): number | null =>
  typeof v === "number" && Number.isInteger(v) && v >= 0 && v <= max ? v : null;

/** O resumo validado, ou null se algum campo for impossível (nunca se corrige em silêncio). */
export function validarResumo(b: unknown): Resumo | null {
  if (!b || typeof b !== "object" || Array.isArray(b)) return null;
  const o = b as Record<string, unknown>;
  const km = typeof o.km === "number" && Number.isFinite(o.km) && o.km >= 0 && o.km <= MAX_KM
    ? Math.round(o.km * 10) / 10
    : null;
  const campos = {
    incidentes: inteiro(o.incidentes, MAX_CONTAGEM),
    contactos: inteiro(o.contactos, MAX_CONTAGEM),
    saidas_pista: inteiro(o.saidas_pista, MAX_CONTAGEM),
    acidentes_causados: inteiro(o.acidentes_causados, MAX_CONTAGEM),
    penalizacoes: inteiro(o.penalizacoes, MAX_CONTAGEM),
    voltas_apagadas: inteiro(o.voltas_apagadas, MAX_CONTAGEM),
    adversarios: inteiro(o.adversarios, 40),
  };
  if (km === null || typeof o.terminou !== "boolean") return null;
  for (const v of Object.values(campos)) if (v === null) return null;
  return { km, ...(campos as { [K in keyof typeof campos]: number }), terminou: o.terminou };
}

/** Corrida limpa só conta com distância e adversários a sério (não "corridas" curtas a solo). */
export const MIN_KM_CORRIDA = 10;
export const MIN_ADVERSARIOS = 3;
/** Corrida limpa: voltas válidas que o servidor tem (prova de que a corrida existiu). */
export const MIN_VOLTAS_CORRIDA = 3;
/** Treino cumprido: voltas válidas que o servidor tem gravadas (não as que a app diz). */
export const MIN_VOLTAS_TREINO = 5;
/** Teto de eventos negativos por sessão (um bug na contagem não destrói uma licença). */
const TETO: Partial<Record<Evento, number>> = {
  contacto: 10,
  penalizacao: 10,
  incidente_causado: 5,
  volta_apagada: 20,
};

/** Os eventos que esta sessão dá. */
export function eventosDoResumo(r: Resumo, s: Sessao): Evento[] {
  const corrida = (TIPOS_CORRIDA as readonly string[]).includes(s.tipo);
  const out: Evento[] = [];
  if (
    corrida && r.terminou && r.km >= MIN_KM_CORRIDA && r.adversarios >= MIN_ADVERSARIOS &&
    s.voltas_validas >= MIN_VOLTAS_CORRIDA &&
    r.contactos === 0 && r.acidentes_causados === 0 && r.penalizacoes === 0
  ) {
    out.push("corrida_limpa");
  }
  if (!corrida && s.voltas_validas >= MIN_VOLTAS_TREINO) out.push("treino_cumprido");
  const repetir = (e: Evento, n: number) => {
    for (let i = 0; i < Math.min(n, TETO[e] ?? n); i++) out.push(e);
  };
  repetir("contacto", r.contactos);
  repetir("penalizacao", r.penalizacoes);
  repetir("incidente_causado", r.acidentes_causados);
  repetir("volta_apagada", r.voltas_apagadas);
  return out;
}

/** Pontos positivos que contam por dia (UTC): mais do que isto no mesmo dia não sobe. */
export const MAX_POSITIVOS_DIA = 30;

/** Eventos fora do limite diário: os programas de treino dão pontos uma só vez cada (9 no
 *  total), por isso não se perdem por terem sido feitos num dia cheio. */
const FORA_DO_LIMITE: ReadonlySet<string> = new Set(["programa_cumprido"]);

/** Um resumo guardado, como a base de dados o devolve para recalcular. */
export interface Guardado {
  dia: string; // AAAA-MM-DD (UTC)
  /** Tipo da sessão, ou "programa" para os pontos de um programa de treino (sem km). */
  tipo: string;
  km: number;
  incidentes: number;
  contactos: number;
  saidas_pista: number;
  acidentes_causados: number;
  penalizacoes: number;
  eventos: string[];
}

/** Os pontos de cada evento deste resumo depois do limite diário (o histórico que o piloto
 *  vê bate com o total). `jaHoje`: positivos que já contaram hoje noutros resumos. */
export function pontosQueContam(eventos: readonly Evento[], jaHoje: number): number[] {
  let dia = jaHoje;
  return eventos.map((e) => {
    const p = PONTOS[e];
    if (p <= 0) return p;
    if (dia + p > MAX_POSITIVOS_DIA) return 0;
    dia += p;
    return p;
  });
}

/** Positivos que já contaram num dia (UTC), a partir dos resumos guardados. */
export function positivosDoDia(resumos: readonly Guardado[], dia: string): number {
  let n = 0;
  for (const r of resumos) {
    if (r.dia !== dia) continue;
    for (const e of r.eventos) {
      if (!Object.hasOwn(PONTOS, e) || FORA_DO_LIMITE.has(e)) continue;
      const p = PONTOS[e as Evento];
      if (p > 0 && n + p <= MAX_POSITIVOS_DIA) n += p;
    }
  }
  return n;
}

/** A licença a partir de todos os resumos (por ordem). Os negativos contam sempre; os
 *  positivos até ao limite diário (e as corridas limpas só se os seus pontos contaram). Os
 *  programas de treino (tipo "programa") contam fora do limite, na sua altura. */
export function licencaDe(resumos: readonly Guardado[]): Estado & { nivel: Nivel } {
  let total = 0;
  let corridasLimpas = 0;
  const positivosDia = new Map<string, number>();
  const seg = { km: 0, incidentes: 0, contactos: 0, saidas_pista: 0, acidentes_causados: 0, penalizacoes: 0 };
  for (const r of resumos) {
    let delta = 0;
    for (const e of r.eventos) {
      if (!Object.hasOwn(PONTOS, e)) continue;
      const p = PONTOS[e as Evento];
      if (p > 0 && !FORA_DO_LIMITE.has(e)) {
        const ja = positivosDia.get(r.dia) ?? 0;
        if (ja + p > MAX_POSITIVOS_DIA) continue;
        positivosDia.set(r.dia, ja + p);
        if (e === "corrida_limpa") corridasLimpas++;
      }
      delta += p;
    }
    total = acumular(total, delta);
    // Segurança: só km de corrida (os de treino a solo diluiriam os incidentes).
    if ((TIPOS_CORRIDA as readonly string[]).includes(r.tipo)) {
      seg.km += r.km;
      seg.incidentes += r.incidentes;
      seg.contactos += r.contactos;
      seg.saidas_pista += r.saidas_pista;
      seg.acidentes_causados += r.acidentes_causados;
      seg.penalizacoes += r.penalizacoes;
    }
  }
  const estado: Estado = { pontos: total, seguranca: seguranca(seg), corridas_limpas: corridasLimpas };
  return { ...estado, nivel: nivel(estado) };
}
