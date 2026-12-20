// Licença do piloto (PLANO §4.11): escada, indicadores de 0 a 100 e pontos.
//
// Funções puras, para o servidor recalcular a licença no fim de cada sessão (e para os
// testes). Dados de entrada vêm dos resumos das sessões (nunca da telemetria bruta).
//
// ⚠️ Todos os números (pesos, limites, pontos e requisitos) são PROPOSTA: o PLANO define a
// escada e os indicadores, não as fórmulas. Afinar no beta com dados reais (nunca inventar
// classificações de pilotos).

export const NIVEIS = [
  "kart",
  "iniciacao",
  "nacional",
  "internacional-c",
  "internacional-b",
  "internacional-a",
  "elite",
] as const;
export type Nivel = (typeof NIVEIS)[number];

export const NOME_NIVEL: Record<Nivel, string> = {
  kart: "Kart",
  iniciacao: "Iniciação",
  nacional: "Nacional",
  "internacional-c": "Internacional C",
  "internacional-b": "Internacional B",
  "internacional-a": "Internacional A",
  elite: "Licença Elite",
};

const clamp100 = (x: number) => Math.round(Math.min(100, Math.max(0, x)));
const finito = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x);

export interface SegurancaDados {
  km: number;
  incidentes: number;
  contactos: number;
  saidas_pista: number;
  /** Acidentes causados ou pilotos tirados da corrida (pesa mais, PLANO). */
  acidentes_causados: number;
  penalizacoes: number;
}

/** Quilómetros mínimos para haver indicador de segurança. */
export const MIN_KM_SEGURANCA = 20;

/** Segurança: 100 sem nada; desce com os eventos por 100 km (os acidentes causados pesam
 *  mais). `null` com poucos km (não se rotula ninguém sem dados). */
export function seguranca(d: SegurancaDados): number | null {
  if (!finito(d.km) || d.km < MIN_KM_SEGURANCA) return null;
  const n = (v: number) => (finito(v) && v > 0 ? v : 0);
  const peso =
    n(d.incidentes) * 1 + n(d.contactos) * 2 + n(d.saidas_pista) * 1 + n(d.penalizacoes) * 3 +
    n(d.acidentes_causados) * 8;
  const por100 = (peso / d.km) * 100;
  return clamp100(100 * Math.exp(-por100 / 10));
}

/** Ritmo: diferença (%) da melhor volta para a referência (mesmo nível, pista e carro).
 *  0 % = 100; 5 % ou mais lento = 0; mais rápido que a referência = 100. */
export function ritmo(melhorMs: number, referenciaMs: number): number | null {
  if (!finito(melhorMs) || !finito(referenciaMs) || melhorMs <= 0 || referenciaMs <= 0) return null;
  const gap = ((melhorMs - referenciaMs) / referenciaMs) * 100;
  return clamp100(100 - Math.max(0, gap) * 20);
}

/** Consistência: variação volta a volta das voltas válidas até 107 % da melhor (as voltas
 *  com erro grande contam à parte). Coeficiente de variação 0 % = 100; 3 % ou mais = 0.
 *  Precisa de pelo menos 3 voltas. */
export function consistencia(voltasMs: number[]): number | null {
  const v = voltasMs.filter((x) => finito(x) && x > 0);
  if (v.length < 3) return null;
  const melhor = Math.min(...v);
  const boas = v.filter((x) => x <= melhor * 1.07);
  if (boas.length < 3) return 0;
  const media = boas.reduce((a, b) => a + b, 0) / boas.length;
  const dp = Math.sqrt(boas.reduce((a, b) => a + (b - media) ** 2, 0) / boas.length);
  const cv = (dp / media) * 100;
  const erros = (v.length - boas.length) / v.length; // voltas fora dos 107 %
  return clamp100(100 - cv * (100 / 3) - erros * 50);
}

export type Evento =
  | "corrida_limpa"
  | "treino_cumprido"
  | "incidente_causado"
  | "contacto"
  | "volta_apagada"
  | "penalizacao";

/** Pontos por evento (proposta). Corridas limpas e treinos sobem; o resto desce. */
export const PONTOS: Record<Evento, number> = {
  corrida_limpa: 10,
  treino_cumprido: 3,
  incidente_causado: -15,
  contacto: -4,
  volta_apagada: -1,
  penalizacao: -6,
};

export function pontos(eventos: Evento[]): number {
  return Math.max(0, eventos.reduce((s, e) => s + (PONTOS[e] ?? 0), 0));
}

export interface Requisitos {
  pontos: number;
  seguranca_min: number;
  corridas_limpas: number;
}

/** Para ENTRAR em cada nível (proposta). Kart é onde se começa. */
export const REQUISITOS: Record<Nivel, Requisitos> = {
  kart: { pontos: 0, seguranca_min: 0, corridas_limpas: 0 },
  iniciacao: { pontos: 30, seguranca_min: 40, corridas_limpas: 2 },
  nacional: { pontos: 80, seguranca_min: 55, corridas_limpas: 5 },
  "internacional-c": { pontos: 160, seguranca_min: 65, corridas_limpas: 10 },
  "internacional-b": { pontos: 280, seguranca_min: 72, corridas_limpas: 18 },
  "internacional-a": { pontos: 450, seguranca_min: 80, corridas_limpas: 30 },
  elite: { pontos: 700, seguranca_min: 88, corridas_limpas: 50 },
};

export interface Estado {
  pontos: number;
  seguranca: number | null;
  corridas_limpas: number;
}

/** O nível mais alto cujos requisitos estão todos cumpridos. Sem indicador de segurança
 *  (poucos km), não passa de Kart. */
export function nivel(e: Estado): Nivel {
  let atual: Nivel = "kart";
  for (const n of NIVEIS) {
    const r = REQUISITOS[n];
    const seg = e.seguranca ?? (r.seguranca_min === 0 ? 0 : -1);
    if (e.pontos >= r.pontos && seg >= r.seguranca_min && e.corridas_limpas >= r.corridas_limpas) atual = n;
    else break; // a escada sobe-se degrau a degrau
  }
  return atual;
}

/** O que falta para o nível seguinte (para a página "A minha licença"). */
export function falta(e: Estado): { proximo: Nivel; pontos: number; seguranca: number; corridas_limpas: number } | null {
  const i = NIVEIS.indexOf(nivel(e));
  if (i === NIVEIS.length - 1) return null;
  const proximo = NIVEIS[i + 1];
  const r = REQUISITOS[proximo];
  return {
    proximo,
    pontos: Math.max(0, r.pontos - e.pontos),
    seguranca: Math.max(0, r.seguranca_min - (e.seguranca ?? 0)),
    corridas_limpas: Math.max(0, r.corridas_limpas - e.corridas_limpas),
  };
}
