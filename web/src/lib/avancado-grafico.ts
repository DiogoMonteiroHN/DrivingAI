/** Modo avançado da sessão: o que a rota devolve e as contas do desenho que correm no browser.
 *  À parte de `avancado.ts` porque esse lê ficheiros de voltas (usa o zlib do Node).
 *  Funções puras: os testes correm no Node sem o Next. */
import type { Sep } from "./tempos.ts";

export type Serie = (number | null)[];

/** Os canais de uma volta na grelha de distância fixa (inteiros; `null` onde não há dados). */
export type Canais = {
  /** Velocidade (km/h). */
  v: Serie;
  /** Acelerador e travão (0 a 100). */
  ac: Serie;
  tr: Serie;
  /** Mudança (a do ponto anterior, nunca um valor entre duas). */
  mu: Serie;
  /** Volante (−100 a 100 % do máximo do jogo). `null`: o jogo não o enviou. */
  vo: Serie | null;
};

/** O que se fez aos pedais à entrada de uma curva: travou (10 % ou mais), só largou o acelerador,
 *  ou nem isso. */
export type Pedal = "trava" | "levanta" | "fundo";

/** O que se mede de uma volta no troço de uma curva; `null` = sem medida clara. */
export type LadoCurva = {
  pedal: Pedal | null;
  /** Onde começa a travar ou, com `pedal` "levanta", onde larga o acelerador. */
  travagemM: number | null;
  /** Metros que andou sem ir a fundo antes de travar (0: travou logo ao largar o acelerador). */
  semFundoM: number | null;
  /** Velocidade no início e no fim do troço: o mesmo metro de pista para as duas voltas. */
  entradaKmh: number | null;
  vminKmh: number | null;
  saidaKmh: number | null;
  aceleracaoM: number | null;
  /** Mudança mais baixa (sem ponto morto nem marcha-atrás). */
  mudanca: number | null;
  ms: number | null;
  /** Numa curva que só o mapa tem: não foi a fundo, mas o `pedal` fica por saber. No fim ainda não
   *  tinha voltado a fundo (pode ser já para a curva seguinte), ou não se viu se só levantou o pé. */
  continua?: true;
};

export type CurvaAvancada = {
  curva: number;
  /** Só o mapa a tem: nenhuma volta da sessão a mediu (faz-se quase sempre a fundo). */
  soNoMapa: boolean;
  /** As outras curvas do circuito que se fazem dentro desta, e onde estão (m). */
  com: { curva: number; em: number }[];
  /** O troço (m desde a meta) e o ponto mais lento (para o número e para o cursor). */
  w0: number;
  w1: number;
  apice: number;
  a: LadoCurva;
  b: LadoCurva | null;
  /** Tempo da volta escolhida menos o da comparação (ms). Positivo = perde. */
  difMs: number | null;
};

export type NumerosVolta = {
  vmaxKmh: number;
  aFundoPct: number;
  aTravarPct: number;
  semPedaisPct: number;
  passagens: number;
};

/** De que lado vem a volta de comparação: s = esta sessão, m = outra sessão minha, e = colega de
 *  equipa, o = volta aberta para estudo de outro piloto, r = um carro da mesma sessão, do ficheiro de
 *  extras da volta escolhida (`id`: "<carro>-<volta dele>"). */
export type Origem = "s" | "m" | "e" | "o" | "r";
export type Referencia = { origem: Origem; id: string };

export type LadoVolta = {
  /** Curto, para legendas e tabelas ("Volta 4", o nome público, a data). */
  nome: string;
  tempoMs: number | null;
  setores: (number | null)[] | null;
  numeros: NumerosVolta | null;
};

export type Frase = { texto: string; de: number; ate: number; curva: number | null; ms: number };

export type Par = {
  a: LadoVolta & { id: string };
  b: (LadoVolta & { ref: Referencia }) | null;
  /** Metros entre dois pontos da grelha e comprimento da pista. */
  passo: number;
  comprimentoM: number;
  canaisA: Canais;
  canaisB: Canais | null;
  /** Diferença acumulada (ms) em cada ponto da grelha: positivo = a escolhida vai atrás. */
  dif: Serie | null;
  /** Diferença entre os tempos oficiais das duas voltas (ms). */
  totalMs: number | null;
  curvas: CurvaAvancada[];
  /** Os números das curvas são os da sessão (os do mapa)? Senão, contados nesta volta. */
  numeracaoDaSessao: boolean;
  resumo: string | null;
  frases: Frase[];
  /** O que convém saber antes de comparar (volta anulada, falhas, pneus…), já em texto. */
  avisos: string[];
};

export type MapaAvancado = {
  largura: number;
  altura: number;
  /** Pontos do contorno no desenho e o metro da pista de cada um (a crescer). */
  pts: [number, number][];
  d: number[];
};

/** Uma volta desta sessão, para escolher. `tele`: tem a telemetria guardada. */
export type VoltaOpcao = { id: string; n: number; ms: number | null; valida: boolean; tele: boolean };
/** Uma volta de fora desta sessão: a data (minha) ou o nome público (de outro piloto). */
export type OpcaoFora = {
  id: string; nome: string; ms: number;
  /** Sabe-se que é da mesma categoria de carro que esta sessão (`categoriaConfirmada`). */
  mesmaCategoria: boolean;
};
/** Das minhas outras sessões (por tempo), a que abre sozinha: a mais rápida das que são de certeza da
 *  mesma categoria ou, sem nenhuma, a mais rápida. */
export const aQueAbre = (minhas: OpcaoFora[]): OpcaoFora | undefined => minhas.find((x) => x.mesmaCategoria) ?? minhas[0];

/** As `max` mais rápidas, por tempo: a primeira é mesmo a melhor. A que abre sozinha entra sempre,
 *  mesmo com `max` mais rápidas do que ela. */
export function maisRapidas(minhas: OpcaoFora[], max: number): OpcaoFora[] {
  const porTempo = [...minhas].sort((a, b) => a.ms - b.ms);
  const [lista, abre] = [porTempo.slice(0, max), aQueAbre(porTempo)];
  return !abre || lista.includes(abre) ? lista : [...lista.slice(0, max - 1), abre];
}

export type LinhaConsumo = { n: number; composto: number | null; kg: number | null; pct: number | null };

/** O que falhou ao comparar (a chave do texto em `comparar`). */
export type ErroPar = "semFicheiro" | "outraPista" | "naoEncontrada";

/** Primeira resposta da rota: tudo menos os pares seguintes. */
export type Arranque = {
  textos: TextosAvancado;
  compostos: Record<string, string>;
  voltas: VoltaOpcao[];
  fora: Record<"m" | "e" | "o", OpcaoFora[]>;
  /** Com que condição se compara, ou porque é que só há esta sessão (frase pronta). */
  contexto: string;
  condicaoConhecida: boolean;
  /** Não se conseguiu ler: as minhas outras sessões, os outros pilotos. */
  falhaMinhas: boolean;
  falhaOutros: boolean;
  /** Só se viram as voltas abertas mais rápidas da pista: pode haver outras que sirvam. */
  abertasCortadas: boolean;
  /** Os números das curvas são os oficiais do circuito: a atribuição das posições delas (ODbL),
   *  que tem de se ver. `null`: sessão com a numeração da app. */
  osm: { contribuidores: string; dados: string; dadosCurvas: string } | null;
  /** `null`: não foi possível ler (não quer dizer que não haja). */
  consumo: { linhas: LinhaConsumo[]; medias: { composto: number | null; voltas: number; kg: number | null; pct: number | null }[] } | null;
  /** Que separadores a mais há nesta sessão. Os dados deles só se pedem ao abrir cada um. */
  extras: { carro: boolean; concorrentes: boolean };
  /** Os dados do carro que faltam podem ainda vir do PC do piloto. */
  podemChegar: boolean;
} & RespostaPar;
export type RespostaPar = { par: Par | null; erro: ErroPar | null; mapa: MapaAvancado | null };

type Dicionario = typeof import("../i18n/dictionaries/pt.json")["conta"]["avancado"];
/** Os textos que o ecrã usa (as frases e os avisos já vêm escritos do servidor). */
export type TextosAvancado = Pick<Dicionario, "separadores" | "comparar" | "engenheiro" | "graficos" | "curvas" | "numeros" | "consumo" | "falta" | "aChegar">;

/** 290 ms → "0,29": chega para dizer quanto custa (as milésimas estão na tabela). */
export const centesimas = (ms: number, sep: Sep) => (Math.abs(ms) / 1000).toFixed(2).replace(".", sep);
/** Com sinal, para os botões das curvas: "+0,29", "−0,08"; menos de 0,02 s é igual: "±0,01". */
export const difCurta = (ms: number, sep: Sep) => `${Math.abs(ms) < IGUAL_MS ? "±" : ms > 0 ? "+" : "−"}${centesimas(ms, sep)}`;
/** Contra um rival, uma travagem ou uma aceleração a menos metros do que isto conta como igual: a volta
 *  do piloto anda um pacote do jogo atrás (até 4 m) e a do rival vem de 5 em 5 m. */
export const IGUAL_RIVAL_M = 5;
/** Abaixo disto (ms, para um lado ou outro) conta como igual: o mesmo do Duelo e da tabela simples. */
export const IGUAL_MS = 20;

/** Diferenças entre valores seguidos: números pequenos e repetidos, que comprimem melhor. */
export function comprimir(s: Serie): Serie {
  let antes = 0;
  return s.map((v) => {
    if (v === null) return null;
    const d = v - antes;
    antes = v;
    return d;
  });
}
export function expandir(s: Serie): Serie {
  let acc = 0;
  return s.map((d) => (d === null ? null : (acc += d)));
}
const emTodas = (c: Canais, f: (s: Serie) => Serie): Canais =>
  ({ v: f(c.v), ac: f(c.ac), tr: f(c.tr), mu: f(c.mu), vo: c.vo && f(c.vo) });
export const comprimirPar = (p: Par): Par => ({
  ...p, canaisA: emTodas(p.canaisA, comprimir), canaisB: p.canaisB && emTodas(p.canaisB, comprimir), dif: p.dif && comprimir(p.dif),
});
export const expandirPar = (p: Par): Par => ({
  ...p, canaisA: emTodas(p.canaisA, expandir), canaisB: p.canaisB && emTodas(p.canaisB, expandir), dif: p.dif && expandir(p.dif),
});

/** O que se vê dos gráficos. `desde`: o metro onde a diferença começa a contar, se não for o
 *  princípio da janela (as janelas abrem um pouco antes do troço). */
export type Janela = { de: number; ate: number; desde?: number };

const JANELA_MIN_M = 40;
/** Margem à volta de um troço ampliado e meia largura ao ampliar no cursor. */
const MARGEM_CURVA_M = 50;
export const MEIA_JANELA_M = 250;

/** Uma janela dentro da pista, com pelo menos 40 m. */
export function janela(de: number, ate: number, comprimentoM: number): Janela {
  let [a, b] = de <= ate ? [de, ate] : [ate, de];
  if (b - a < JANELA_MIN_M) {
    const meio = (a + b) / 2;
    [a, b] = [meio - JANELA_MIN_M / 2, meio + JANELA_MIN_M / 2];
  }
  const largura = Math.min(b - a, comprimentoM);
  a = Math.min(Math.max(0, a), comprimentoM - largura);
  return { de: Math.round(a), ate: Math.round(a + largura) };
}

/** O troço ampliado, com um bocado de pista antes e depois. A diferença conta desde o princípio
 *  dele: no fim lê-se o que a tabela e a frase dizem que custou. */
export const janelaDoTroco = (t: { w0: number; w1: number }, comprimentoM: number): Janela =>
  ({ ...janela(t.w0 - MARGEM_CURVA_M, t.w1 + MARGEM_CURVA_M, comprimentoM), desde: t.w0 });

/** Valor num ponto da grelha (o mais perto do metro pedido). */
export const indiceEm = (d: number, passo: number, n: number) => Math.min(Math.max(Math.round(d / passo), 0), n - 1);

/** O valor no próprio metro, entre os dois pontos da grelha: a perder 40 km/h, os 5 m da grelha
 *  são 0,04 s, e a leitura já não batia com a tabela. Ao lado de um buraco, o ponto mais perto. */
export function valorEm(s: Serie, passo: number, d: number): number | null {
  const x = Math.min(Math.max(d / passo, 0), s.length - 1);
  const i = Math.floor(x);
  const [a, b] = [s[i], s[Math.min(i + 1, s.length - 1)]];
  return a === null || b === null ? s[indiceEm(d, passo, s.length)] : Math.round(a + (b - a) * (x - i));
}

/** Caminho SVG de uma série: x em metros, y de 0 (topo) a 100 (fundo) entre `max` e `min`. Onde
 *  não há dados a linha corta (não se liga o que não se mediu). `degraus`: para a mudança. */
export function linha(s: Serie, passo: number, min: number, max: number, j?: Janela, degraus = false): string {
  const y = (v: number) => Math.round((1 - (v - min) / (max - min)) * 1000) / 10;
  const [i0, i1] = j ? [Math.max(0, Math.floor(j.de / passo) - 1), Math.min(s.length - 1, Math.ceil(j.ate / passo) + 1)] : [0, s.length - 1];
  let out = "";
  let antes: number | null = null;
  for (let i = i0; i <= i1; i++) {
    const v = s[i];
    if (v === null) {
      antes = null;
      continue;
    }
    if (antes === null) out += `M${i * passo},${y(v)}`;
    else if (degraus) out += v === antes ? `H${i * passo}` : `H${i * passo}V${y(v)}`;
    else out += `L${i * passo},${y(v)}`;
    antes = v;
  }
  return out;
}

/** Área entre a série e uma base (para encher por baixo do traço). */
export function area(s: Serie, passo: number, min: number, max: number, base: number, j?: Janela): string {
  const y = (v: number) => Math.round((1 - (v - min) / (max - min)) * 1000) / 10;
  const [i0, i1] = j ? [Math.max(0, Math.floor(j.de / passo) - 1), Math.min(s.length - 1, Math.ceil(j.ate / passo) + 1)] : [0, s.length - 1];
  let out = "";
  let inicio: number | null = null;
  for (let i = i0; i <= i1 + 1; i++) {
    const v = i <= i1 ? s[i] : null;
    if (v === null) {
      if (inicio !== null) out += `L${(i - 1) * passo},${y(base)}Z`;
      inicio = null;
      continue;
    }
    if (inicio === null) {
      out += `M${i * passo},${y(base)}`;
      inicio = i;
    }
    out += `L${i * passo},${y(v)}`;
  }
  return out;
}

/** A diferença vista a partir de um metro: aí fica a zero, e vê-se só o que se perde dali para
 *  a frente. Sem dados nesse ponto, o primeiro a seguir. */
export function difDesde(dif: Serie, passo: number, desde: number): Serie {
  const base = valorEm(dif, passo, desde) ?? dif.find((v, i) => i * passo >= desde && v !== null) ?? 0;
  return dif.map((v) => (v === null ? null : v - base));
}

/** Escala da diferença (ms): simétrica não é preciso, mas o zero está sempre à vista e há sempre
 *  pelo menos 0,1 s de altura (uma diferença de milésimos não parece uma montanha). */
export function escalaDif(dif: Serie, passo: number, j: Janela): { min: number; max: number } {
  let [min, max] = [0, 0];
  const n = dif.length;
  for (let i = indiceEm(j.de, passo, n); i <= indiceEm(j.ate, passo, n); i++) {
    const v = dif[i];
    if (v === null) continue;
    if (v < min) min = v;
    if (v > max) max = v;
  }
  const folga = Math.max((max - min) * 0.12, 5);
  max += folga;
  min -= folga;
  if (max - min < 100) {
    const falta = (100 - (max - min)) / 2;
    max += falta;
    min -= falta;
  }
  return { min, max };
}

/** Marcas redondas do eixo dentro da janela (no máximo umas seis). */
export function marcas(j: Janela, maximo = 6): number[] {
  const largura = Math.max(j.ate - j.de, 1);
  const passos = [10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10_000];
  const p = passos.find((x) => largura / x <= maximo) ?? 20_000;
  const out: number[] = [];
  for (let d = Math.ceil(j.de / p) * p; d <= j.ate; d += p) out.push(d);
  return out;
}

/** Onde está o metro `d` no desenho do mapa. O contorno é fechado: antes do primeiro ponto e
 *  depois do último, o caminho é o que passa pela meta. */
export function noMapa(m: MapaAvancado, d: number, comprimentoM: number): [number, number] {
  const n = m.pts.length;
  let lo = 0;
  let hi = n;
  while (lo < hi) {
    const k = (lo + hi) >> 1;
    if (m.d[k] >= d) hi = k;
    else lo = k + 1;
  }
  const i1 = lo % n;
  const i0 = (lo - 1 + n) % n;
  const d0 = lo === 0 ? m.d[i0] - comprimentoM : m.d[i0];
  const d1 = lo === n ? m.d[0] + comprimentoM : m.d[i1];
  const k = d1 > d0 ? Math.min(Math.max((d - d0) / (d1 - d0), 0), 1) : 0;
  const [p, q] = [m.pts[i0], m.pts[i1]];
  return [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k];
}

/** Os pontos do contorno entre dois metros (para realçar o troço ampliado). */
export function trocoNoMapa(m: MapaAvancado, j: Janela, comprimentoM: number): [number, number][] {
  const meio = m.pts.filter((_, i) => m.d[i] > j.de && m.d[i] < j.ate);
  return [noMapa(m, j.de, comprimentoM), ...meio, noMapa(m, j.ate, comprimentoM)];
}

/** "1" ou, com outras curvas dentro dela, "1+2". */
export const nomeDaCurva = (c: Pick<CurvaAvancada, "curva" | "com">): string =>
  [c.curva, ...c.com.map((x) => x.curva)].sort((a, b) => a - b).join("+");

/** O número de cada curva e o metro dela, para o mapa e para cima dos gráficos. As que a sessão
 *  mediu primeiro: se não couberem todas, ficam essas. */
export const numerosNaPista = (curvas: CurvaAvancada[]): { n: number; em: number; forte: boolean }[] =>
  curvas.flatMap((c) => [{ n: c.curva, em: c.apice, forte: !c.soNoMapa }, ...c.com.map((x) => ({ n: x.curva, em: x.em, forte: false }))])
    .sort((a, b) => Number(b.forte) - Number(a.forte));

/** A curva onde está este metro, ou null (reta). */
export const curvaEm = (curvas: CurvaAvancada[], d: number): CurvaAvancada | null =>
  curvas.find((c) => d >= c.w0 && d <= c.w1) ?? null;

/** Onde ler o que um troço custou: no último metro dele que ainda tem o nome dele (o fim de uma
 *  reta já é a curva seguinte). */
export const fimDoTroco = (curvas: CurvaAvancada[], ate: number): number =>
  curvaEm(curvas, ate)?.w1 === ate ? ate : ate - 1;

/** A curva seguinte (+1) ou a anterior (−1) a partir de um metro; dá a volta na meta. */
export function curvaVizinha(curvas: CurvaAvancada[], d: number, sentido: 1 | -1): CurvaAvancada | null {
  if (curvas.length === 0) return null;
  const aqui = curvaEm(curvas, d);
  if (sentido === 1) return curvas.find((c) => c.w0 > (aqui ? aqui.w0 : d)) ?? curvas[0];
  return [...curvas].reverse().find((c) => c.w0 < (aqui ? aqui.w0 : d)) ?? curvas[curvas.length - 1];
}
