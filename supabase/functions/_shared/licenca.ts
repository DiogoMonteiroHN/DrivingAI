// Licença do piloto (PLANO §4.11): escada, indicadores de 0 a 100 e pontos.
//
// Funções puras, para o servidor recalcular a licença no fim de cada sessão (e para os
// testes). Dados de entrada vêm dos resumos das sessões (nunca da telemetria bruta).
//
// ⚠️ ANTES DE CALCULAR A LICENÇA A SÉRIO (parte 2): as sessões e voltas são escritas pela
// app do piloto (e podem ser apagadas por ele). A licença tem de vir de resumos validados
// pelo servidor e os eventos não podem desaparecer ao apagar uma sessão; a segurança deve
// contar só km de corrida (os km de treino a solo diluiriam os incidentes); e convém
// apresentá-la como "a partir das sessões gravadas" (o piloto pode não gravar uma corrida).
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

/** 0..100 arredondado; um resultado não finito (contas estranhas) é "sem dados". */
const clamp100 = (x: number): number | null => (Number.isFinite(x) ? Math.round(Math.min(100, Math.max(0, x))) : null);
/** Tempos de volta plausíveis (como na tabela laps: 1 ms a 1 h). */
const voltaOk = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x) && x > 0 && x <= 3_600_000;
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
  return clamp100(100 * Math.exp(-por100 / 10)); // proposta: 10 eventos pesados/100 km ≈ 37
}

/** Ritmo: diferença (%) da melhor volta para a referência (mesmo nível, pista e carro).
 *  0 % = 100; 5 % ou mais lento = 0; mais rápido que a referência = 100. */
export function ritmo(melhorMs: number, referenciaMs: number): number | null {
  if (!voltaOk(melhorMs) || !voltaOk(referenciaMs)) return null;
  // Metade do tempo da referência não é uma volta real (atalho, erro de dados).
  if (melhorMs < referenciaMs * 0.5) return null;
  const gap = ((melhorMs - referenciaMs) / referenciaMs) * 100;
  return clamp100(100 - Math.max(0, gap) * 20); // proposta: cada 1 % mais lento tira 20
}

/** Consistência: variação volta a volta das voltas válidas. Cada volta conta no máximo
 *  como 107 % da melhor (uma volta com um erro grande pesa o mesmo que uma a 107 %: a nota
 *  nunca sobe por estragar mais uma volta). Coeficiente de variação 0 % = 100; 3 % ou mais
 *  = 0 (proposta). Precisa de pelo menos 3 voltas. */
export function consistencia(voltasMs: number[]): number | null {
  const v = voltasMs.filter(voltaOk);
  if (v.length < 3) return null;
  let melhor = Infinity;
  for (const x of v) if (x < melhor) melhor = x; // sem Math.min(...v): muitas voltas rebentavam a pilha
  const teto = melhor * 1.07;
  let soma = 0;
  for (const x of v) soma += Math.min(x, teto);
  const media = soma / v.length;
  let q = 0;
  for (const x of v) q += (Math.min(x, teto) - media) ** 2;
  const cv = (Math.sqrt(q / v.length) / media) * 100;
  return clamp100(100 - cv * (100 / 3));
}

export type Evento =
  | "corrida_limpa"
  | "treino_cumprido"
  | "incidente_causado"
  | "contacto"
  | "volta_apagada"
  | "penalizacao"
  /** Um programa de treino (PLANO §6D) feito pela primeira vez: uma só vez por programa. */
  | "programa_cumprido";

/** Pontos por evento (proposta). Corridas limpas e treinos sobem; o resto desce.
 *  ⚠️ Antes de os usar: mínimos por corrida (distância, adversários) e limite diário, para
 *  não se subir com muitas "corridas" curtas a solo. */
export const PONTOS: Record<Evento, number> = {
  corrida_limpa: 10,
  treino_cumprido: 3,
  incidente_causado: -15,
  contacto: -4,
  volta_apagada: -1,
  penalizacao: -6,
  // Decisão do Claude (21/12/2026, o Diogo pode mudar): o mesmo que um treino cumprido, uma só
  // vez por programa (9 programas = 27 no máximo). A base de dados guarda este valor quando dá
  // os pontos (atribuir_pontos_programas, migração 20261220035000).
  programa_cumprido: 3,
};

/** Soma dos pontos de uma lista de eventos (pode ser negativa: soma sessão a sessão dá o
 *  mesmo que o histórico todo). Eventos desconhecidos (ex.: de JSON) valem 0. */
export function pontos(eventos: readonly string[]): number {
  let s = 0;
  for (const e of eventos) if (Object.hasOwn(PONTOS, e)) s += PONTOS[e as Evento];
  return s;
}

/** Total guardado depois de uma sessão: nunca abaixo de zero (o corte só aqui). */
export function acumular(total: number, delta: number): number {
  const t = (Number.isFinite(total) ? total : 0) + (Number.isFinite(delta) ? delta : 0);
  return Math.max(0, t);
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
/** `seguranca: null` = ainda faltam km para haver indicador (não "pontos de segurança"). */
export function falta(
  e: Estado,
): { proximo: Nivel; pontos: number; seguranca: number | null; corridas_limpas: number } | null {
  const i = NIVEIS.indexOf(nivel(e));
  if (i === NIVEIS.length - 1) return null;
  const proximo = NIVEIS[i + 1];
  const r = REQUISITOS[proximo];
  return {
    proximo,
    pontos: Math.max(0, r.pontos - (Number.isFinite(e.pontos) ? e.pontos : 0)),
    seguranca: e.seguranca === null || !Number.isFinite(e.seguranca)
      ? null
      : Math.max(0, r.seguranca_min - e.seguranca),
    corridas_limpas: Math.max(0, r.corridas_limpas - (Number.isFinite(e.corridas_limpas) ? e.corridas_limpas : 0)),
  };
}
