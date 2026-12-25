/** O que o modo avançado mostra dos extras da volta: a linha do carro (`lap_extras.carro`), o quadro
 *  dos concorrentes (`sessao_concorrentes.dados`) e as contas sobre os canais do ficheiro. Contrato em
 *  `docs/formatos/EXTRAS-DA-VOLTA.md`. Funções puras, sem Node: correm no browser.
 *
 *  Uma chave que falta é um dado que não se mediu: aqui dá `null` e não se desenha, nunca 0. */
import type { Serie } from "./avancado-grafico.ts";
import type { Coluna, Rodas } from "./extras-formato.ts";

type Quatro = (number | null)[];
export type EstadoCarro = Partial<Record<
  | "comp" | "comp_real" | "idade" | "comb_kg" | "ers_mj" | "asa_fe" | "asa_fd" | "asa_t" | "fundo" | "difusor" | "lateral" | "caixa" | "motor"
  | "ice" | "mguh" | "mguk" | "es" | "ce" | "tc" | "avarias", number>> & Partial<Record<"desg" | "trav" | "bolhas", Quatro>>;
export type CarroDaVolta = {
  boxes: boolean; ini?: EstadoCarro; fim?: EstadoCarro;
} & Partial<Record<"ers_gasto_mj" | "ers_mguk_mj" | "ers_mguh_mj" | "rpm_max" | "motor_max_c", number>>
  & Partial<Record<"pneu_max_c" | "travao_max_c", Quatro>>;

type Dicionario = typeof import("../i18n/dictionaries/pt.json")["conta"]["avancado"];
export type TextosExtras = Pick<Dicionario, "carro" | "concorrentes">;

/** O que a rota dos extras devolve sem `volta`. */
export type RespostaExtras = {
  textos: TextosExtras;
  /** Nome de cada composto e de cada equipa que aparecem. */
  compostos: Record<string, string>;
  equipas: Record<string, string>;
  linhas: { numero: number; carro: CarroDaVolta }[];
  /** Voltas com ficheiro (canais ao longo da pista e rivais). */
  ficheiros: number[];
  /** `null`: não há, ou os concorrentes estão desligados. */
  quadro: { carros: CarroQuadro[]; final: boolean; corrida: boolean } | null;
};

/** A app guarda no PC, até 14 dias, o que ainda não conseguiu enviar (sem rede, app fechada, ou a
 *  Política de Privacidade por aceitar). Numa sessão mais nova do que isso, não haver dados do carro
 *  não quer dizer que não existam. Só no F1 25: dos outros jogos só chega a rotação do motor. */
const ESPERA_NA_APP_MS = 14 * 24 * 3600 * 1000;
export const podemChegar = (s: { jogo: string; created_at: string }, agora = Date.now()): boolean =>
  s.jogo === "f1-25" && agora - Date.parse(s.created_at) < ESPERA_NA_APP_MS;

/** As rodas como se vê o carro de cima: o jogo escreve trás-esq., trás-dir., frente-esq., frente-dir. */
export const RODAS = [
  { id: "fe", i: 2 }, { id: "fd", i: 3 }, { id: "te", i: 0 }, { id: "td", i: 1 },
] as const;

const medidos = (s: Coluna | undefined): number[] => (s ?? []).filter((v): v is number => v !== null);
export const maximo = (s: Coluna | undefined): number | null => medidos(s).reduce<number | null>((m, v) => (m === null || v > m ? v : m), null);
const minimo = (s: Coluna | undefined): number | null => medidos(s).reduce<number | null>((m, v) => (m === null || v < m ? v : m), null);

/** Primeiro e último valor medidos de uma coluna. */
export function pontas(s: Coluna | undefined): { ini: number | null; fim: number | null } {
  const m = medidos(s);
  return { ini: m[0] ?? null, fim: m[m.length - 1] ?? null };
}

/** A escala comum às quatro rodas, em números redondos: só assim se vê qual está mais quente. */
export function escalaRodas(rodas: Rodas): { min: number; max: number; grelha: number[] } | null {
  const [a, b] = [Math.min(...rodas.map((r) => minimo(r) ?? Infinity)), Math.max(...rodas.map((r) => maximo(r) ?? -Infinity))];
  return a > b ? null : escala(a, b);
}

/** Uma escala redonda que cobre [a, b], com 2 a 4 linhas de grelha. */
export function escala(a: number, b: number): { min: number; max: number; grelha: number[] } {
  const alto = Math.max(b - a, 1e-9);
  const degrau = [0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 5000].find((x) => alto / x <= 3) ?? 10_000;
  const redondo = (x: number) => Math.round(x * 1000) / 1000;
  const [min, max] = [Math.floor(a / degrau) * degrau, Math.max(Math.ceil(b / degrau) * degrau, Math.floor(a / degrau) * degrau + degrau)];
  const grelha: number[] = [];
  for (let v = min; v <= max + degrau / 2; v += degrau) grelha.push(redondo(v));
  return { min: redondo(min), max: redondo(max), grelha };
}

export type Passagem = {
  /** O metro onde a mudança já é a nova. */
  em: number; de: number; para: number;
  /** Rotação a que subiu e o metro onde a teve. */
  rpm: number | null; rpmEm: number;
};
/** Até onde se procura, para trás, a rotação antes da troca: a mudança vem da volta normal, que anda
 *  um pacote atrás dos extras (até 4 m), e a rotação cai em poucos metros. */
const RECUO_M = 10;

/** Onde se trocou de mudança. Ponto morto e marcha-atrás não contam, e por cima de um buraco não se
 *  sabe onde foi. Na descida não se diz a rotação: a que interessa seria a de depois. */
export function passagens(mudanca: Serie, passo: number, rpm: Coluna | undefined, passoRpm: number): Passagem[] {
  const out: Passagem[] = [];
  let antes: number | null = null;
  mudanca.forEach((m, k) => {
    if (m === null) antes = null;
    if (m === null || m < 1) return;
    if (antes !== null && m !== antes) {
      const em = k * passo;
      const desde = Math.max(0, Math.floor((em - passo - RECUO_M) / passoRpm));
      const perto = m > antes ? rpm?.slice(desde, Math.floor(em / passoRpm) + 1) ?? [] : [];
      const topo = maximo(perto);
      out.push({ em, de: antes, para: m, rpm: topo, rpmEm: topo === null ? em : (desde + perto.lastIndexOf(topo)) * passoRpm });
    }
    antes = m;
  });
  return out;
}

export type SubidaDeCaixa = { de: number; para: number; vezes: number; media: number; min: number; max: number };
/** A que rotação se sobe de cada mudança. Uma que saltou outra (duas em poucos metros) não conta. */
export function subidas(lista: Passagem[]): SubidaDeCaixa[] {
  const grupos = new Map<number, number[]>();
  for (const p of lista) if (p.para === p.de + 1 && p.rpm !== null) grupos.set(p.de, [...(grupos.get(p.de) ?? []), p.rpm]);
  return [...grupos].sort(([a], [b]) => a - b).map(([de, r]) => ({
    de, para: de + 1, vezes: r.length, media: Math.round(r.reduce((x, y) => x + y, 0) / r.length), min: Math.min(...r), max: Math.max(...r),
  }));
}

export type Toque = { de: number; ate: number; mudanca: number };
/** O topo da rotação da volta e o que conta como parada nele. Medida nossa, por afinar com voltas do
 *  jogo: o limite exato do motor é o `m_maxRPM` do CarStatus, que a app ainda não grava. */
const TOPO = 0.985;
const PARADA = 0.005;
const PARADA_M = 25;
const A_FUNDO_PCT = 90;

/** Quantas vezes o motor ficou no limitador: rotação no topo da volta e parada durante 25 m ou mais, a
 *  fundo e sem trocar de mudança. A acelerar, mesmo em 7.ª, a rotação sobe mais do que isso; na mudança
 *  mais alta da volta não se conta, porque aí também pode ser só a velocidade máxima. `null`: não se
 *  mediu a rotação. */
export function toquesNoLimitador(rpm: Coluna | undefined, passoRpm: number, acelerador: Serie, mudanca: Serie, passo: number): Toque[] | null {
  const topo = maximo(rpm);
  if (!rpm || topo === null) return null;
  const maisAlta = maximo(mudanca) ?? 0;
  const em = (s: Serie, k: number) => s[Math.round((k * passoRpm) / passo)] ?? null;
  const n = Math.ceil(PARADA_M / passoRpm);
  const out: Toque[] = [];
  const serve = (k: number, m: number | null) => {
    const [r, a, g] = [rpm[k], em(acelerador, k), em(mudanca, k)];
    return r !== null && r >= topo * TOPO && a !== null && a >= A_FUNDO_PCT && g !== null && g >= 1 && g < maisAlta && (m === null || g === m);
  };
  for (let k = 0; k < rpm.length; k++) {
    if (!serve(k, null)) continue;
    const mudou = em(mudanca, k) as number;
    let fim = k;
    while (fim + 1 < rpm.length && serve(fim + 1, mudou)) fim++;
    for (let i = k; i + n <= fim; i++) {
      const bocado = rpm.slice(i, i + n + 1) as number[];
      if (Math.max(...bocado) - Math.min(...bocado) <= topo * PARADA) {
        out.push({ de: i * passoRpm, ate: fim * passoRpm, mudanca: mudou });
        break;
      }
    }
    k = fim;
  }
  return out;
}

/** Os bocados em que um estado esteve ligado (asa aberta, modo de ultrapassagem): [de, ate] em metros. */
export function ligado(s: Coluna | undefined, passo: number): [number, number][] | null {
  if (!s || medidos(s).length === 0) return null;
  const out: [number, number][] = [];
  s.forEach((v, k) => {
    if (v !== 1) return;
    const u = out[out.length - 1];
    if (u && u[1] === k * passo) u[1] = (k + 1) * passo;
    else out.push([k * passo, (k + 1) * passo]);
  });
  return out;
}

const PECAS = ["asa_fe", "asa_fd", "asa_t", "fundo", "difusor", "lateral", "caixa", "motor"] as const;
const COMPONENTES = ["ice", "tc", "mguh", "mguk", "es", "ce"] as const;
const AVARIAS = [[1, "drs"], [2, "ers"], [4, "partiu"], [8, "gripou"]] as const;
export type Peca = (typeof PECAS)[number];
export type Componente = (typeof COMPONENTES)[number];
export type Avaria = (typeof AVARIAS)[number][1];
type Mudou<T> = { id: T; ini: number | null; fim: number };

/** Os danos no fim da volta (só os que há, do maior para o menor) e as avarias. `null`: o jogo não
 *  disse nada sobre danos (contrarrelógio, volta sem fim medido). Lista vazia: sem danos. */
export function danos(c: CarroDaVolta | undefined): { pecas: Mudou<Peca>[]; avarias: Avaria[] } | null {
  const f = c?.fim;
  if (!f || !(PECAS.some((p) => f[p] !== undefined) || f.avarias !== undefined)) return null;
  return {
    pecas: PECAS.flatMap((id) => (f[id] ? [{ id, ini: c.ini?.[id] ?? null, fim: f[id] as number }] : [])).sort((a, b) => b.fim - a.fim),
    avarias: AVARIAS.flatMap(([bit, id]) => ((f.avarias ?? 0) & bit ? [id] : [])),
  };
}

/** Desgaste de cada componente do motor, para os que o jogo disse. */
export const componentes = (c: CarroDaVolta | undefined): Mudou<Componente>[] =>
  COMPONENTES.flatMap((id) => (c?.fim?.[id] === undefined ? [] : [{ id, ini: c.ini?.[id] ?? null, fim: c.fim[id] as number }]));

/** O valor de cada roda, pela ordem do ecrã. `null`: não se mediu em nenhuma. */
export function porRoda(l: Quatro | undefined): Quatro | null {
  const v = l && RODAS.map((r) => l[r.i] ?? null);
  return v?.some((x) => x !== null) ? v : null;
}
/** Quanto se gastou de cada pneu na volta, onde se mediram as duas pontas. `null`: não há, ou o carro
 *  entrou e saiu das boxes nela e trocou de pneus: o princípio é de um jogo e o fim é de outro. */
export function gastoNaVolta(c: CarroDaVolta | undefined): Quatro | null {
  const { ini, fim } = c ?? {};
  const [a, b] = [porRoda(ini?.desg), porRoda(fim?.desg)];
  const gasto = a && b && a.map((x, i) => { const y = b[i]; return x === null || y === null ? null : y - x; });
  if (!gasto?.some((x) => x !== null)) return null;
  const mudou = (k: "comp" | "comp_real") => ini?.[k] !== undefined && fim?.[k] !== undefined && ini[k] !== fim[k];
  // O mesmo jogo só envelhece uma volta de cada vez, e nenhum pneu desgasta para menos.
  const voltas = ini?.idade === undefined || fim?.idade === undefined ? 0 : fim.idade - ini.idade;
  const outroJogo = mudou("comp") || mudou("comp_real") || voltas < 0 || (!!c?.boxes && voltas > 1) || gasto.some((x) => x !== null && x < 0);
  return outroJogo ? null : gasto;
}

/** Escreve números na língua do piloto, com o sinal menos a sério. O que arredonda para zero não leva
 *  sinal: −0,1 kW sem casas é "0", nunca "−0". */
export function escritor(lingua: string): (v: number, casas?: number) => string {
  const f = [0, 1, 2].map((n) => new Intl.NumberFormat(lingua, { minimumFractionDigits: n, maximumFractionDigits: n }));
  return (v, casas = 0) => f[casas].format(Number(v.toFixed(casas)) || 0).replace("-", "−");
}

/* ---------- Concorrentes ---------- */

type Lista = (number | null)[];
export type CarroQuadro = {
  carro: number; ia: boolean; eu?: boolean;
  voltas?: Partial<Record<"t" | "s1" | "s2" | "s3" | "ok" | "meta" | "pos" | "comp" | "idade" | "box" | "pen", Lista>>;
} & Partial<Record<"equipa" | "grelha" | "pos" | "estado" | "paragens" | "pen_s" | "avisos", number>>;

export type VoltaCarro = { n: number; ms: number | null; setores: Lista; comp: number | null; idade: number | null; valida: boolean; boxes: boolean };
/** As voltas acabadas de um carro. `boxes`: parou nela ou saiu das boxes nela. */
export function voltasDoCarro(c: CarroQuadro): VoltaCarro[] {
  const v = c.voltas ?? {};
  const n = Math.max(0, ...Object.values(v).map((l) => l?.length ?? 0));
  const box = (i: number) => v.box?.[i] ?? null;
  const parou = (i: number) => i >= 0 && box(i) !== null && (box(i) as number) > (i > 0 ? box(i - 1) ?? (box(i) as number) : 0);
  return Array.from({ length: n }, (_, i) => ({
    n: i + 1, ms: v.t?.[i] ?? null, setores: [v.s1?.[i] ?? null, v.s2?.[i] ?? null, v.s3?.[i] ?? null],
    comp: v.comp?.[i] ?? null, idade: v.idade?.[i] ?? null, valida: v.ok?.[i] !== 0, boxes: parou(i) || parou(i - 1),
  }));
}

/** Menos voltas do que isto não fazem um ritmo. */
export const MIN_RITMO = 3;
const mediana = (l: number[]): number => {
  const s = [...l].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2] : Math.round((s[s.length / 2 - 1] + s[s.length / 2]) / 2);
};

export type LinhaQuadro = {
  carro: number; eu: boolean; ia: boolean; equipa: number | null; pos: number | null; grelha: number | null; estado: number | null;
  melhor: { ms: number; volta: number } | null;
  /** O melhor de cada setor, em qualquer volta válida. */
  setores: Lista;
  /** Mediana das voltas válidas, sem a primeira nem as de boxes. */
  ritmo: { ms: number; voltas: number } | null;
  pneus: { comp: number; voltas: number }[];
  paragens: number | null; penS: number | null; avisos: number | null;
  voltas: VoltaCarro[];
};

/** Uma linha por carro, pela posição (sem posição, no fim, pelo índice). */
export function linhasDoQuadro(carros: CarroQuadro[]): LinhaQuadro[] {
  return carros.map((c): LinhaQuadro => {
    const voltas = voltasDoCarro(c);
    const boas = voltas.filter((v) => v.valida && v.ms !== null);
    const melhor = boas.reduce<VoltaCarro | null>((m, v) => (!m || (v.ms as number) < (m.ms as number) ? v : m), null);
    const deRitmo = boas.filter((v) => v.n > 1 && !v.boxes).map((v) => v.ms as number);
    const pneus: LinhaQuadro["pneus"] = [];
    voltas.forEach((v, i) => {
      if (v.comp === null) return;
      const [u, a] = [pneus[pneus.length - 1], voltas[i - 1]];
      const novos = v.idade !== null && a?.idade != null && v.idade <= a.idade;
      if (u && u.comp === v.comp && !novos) u.voltas++;
      else pneus.push({ comp: v.comp, voltas: 1 });
    });
    return {
      carro: c.carro, eu: !!c.eu, ia: c.ia, equipa: c.equipa ?? null, pos: c.pos ?? null, grelha: c.grelha ?? null, estado: c.estado ?? null,
      melhor: melhor && { ms: melhor.ms as number, volta: melhor.n },
      setores: [0, 1, 2].map((k) => minimo(boas.map((v) => v.setores[k]))),
      ritmo: deRitmo.length >= MIN_RITMO ? { ms: mediana(deRitmo), voltas: deRitmo.length } : null,
      pneus, paragens: c.paragens ?? null, penS: c.pen_s ?? null, avisos: c.avisos ?? null, voltas,
    };
  }).sort((a, b) => (a.pos ?? 99) - (b.pos ?? 99) || a.carro - b.carro);
}

/** Distância ao líder na última volta que os dois acabaram (só corridas): os instantes em que cada um
 *  cruzou a meta. `voltas`: quantas a menos, só com a corrida acabada. */
export function distanciaAoLider(carros: CarroQuadro[], final: boolean): Map<number, { ms: number } | { voltas: number }> {
  const out = new Map<number, { ms: number } | { voltas: number }>();
  const lider = carros.find((c) => c.pos === 1)?.voltas?.meta;
  if (!lider) return out;
  const ultima = (l: Lista) => l.reduce<number>((m, v, i) => (v === null ? m : i), -1);
  for (const c of carros) {
    const meta = c.voltas?.meta;
    if (!meta || c.pos === 1) continue;
    const [n, dele] = [ultima(meta), ultima(lider)];
    if (n < 0 || dele < 0) continue;
    if (final && n < dele) {
      if (c.estado === 3) out.set(c.carro, { voltas: dele - n });
      continue;
    }
    const i = Math.min(n, dele);
    const [x, y] = [meta[i], lider[i]];
    if (x != null && y != null && x >= y) out.set(c.carro, { ms: x - y });
  }
  return out;
}

/** Os dois carros volta a volta. Escala: das voltas de ritmo, sem a primeira nem as de boxes e até 7 %
 *  acima da mais rápida; as outras (também as de safety car) saem pelo topo e estão na tabela. Senão,
 *  uma só volta lenta esmagava as diferenças que interessam. */
const ESCALA_RITMO = 1.07;
export function ritmoLadoALado(eu: VoltaCarro[], outro: VoltaCarro[]): {
  voltas: { n: number; a: VoltaCarro | null; b: VoltaCarro | null; difMs: number | null }[]; min: number; max: number;
} | null {
  const n = Math.max(eu.length, outro.length);
  const voltas = Array.from({ length: n }, (_, i) => {
    const [a, b] = [eu[i] ?? null, outro[i] ?? null];
    return { n: i + 1, a, b, difMs: a?.ms != null && b?.ms != null ? a.ms - b.ms : null };
  });
  const tempos = voltas.flatMap((v) => [v.a?.ms, v.b?.ms]).filter((v): v is number => v != null);
  if (tempos.length === 0) return null;
  const min = Math.min(...tempos);
  const deRitmo = voltas.slice(1).flatMap((v) => [v.a, v.b]).flatMap((v) => (v?.ms != null && !v.boxes ? [v.ms] : []));
  const max = Math.max(...(deRitmo.length ? deRitmo : tempos));
  return { voltas, min, max: Math.min(max, Math.round(min * ESCALA_RITMO)) };
}
