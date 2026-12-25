/** Modo avançado da sessão: duas voltas lado a lado, por distância na pista. Contas feitas com
 *  as amostras todas do ficheiro (a grelha é só para desenhar); os troços das curvas e as medidas
 *  são os do Duelo (`duelo.ts`). Funções puras, com testes. */
import type { Canais, CurvaAvancada, LadoCurva, MapaAvancado, NumerosVolta, Pedal, Referencia, Serie } from "./avancado-grafico.ts";
import { zonasDasCurvas, zonasDaSessao, type ZonaCurva } from "./anulada.ts";
import { ACEL_FUNDO, MARGEM_FIM_M, QUEDA_KMH, TRAVAO, trocosDaSessao, trocosDasMedidas, trocosDetetados, type MedidaTroco, type Troco } from "./duelo.ts";
import { lerRival } from "./extras-rival.ts";
import { aoLongo, desenho, escolherMapa, pontoPerto, type Mapa } from "./mapa.ts";
import { primeiroIndice, tempoEm, velocidadeEm, type Amostra } from "./volta-ficheiro.ts";

/** Mais do que isto sem amostras é uma falha: não se liga nem se mede por cima. */
export const FALHA_M = 50;
/** Mais do que isto entre duas amostras (ms) é um buraco: o desenho ainda as liga, mas o que lá
 *  se passou não se viu, e nenhuma medida pode sair dali. Cabem os 100 ms de um jogo a 10 pacotes
 *  por segundo; são uns 12 m a 300 km/h e 3 m a 70 km/h. */
const BURACO_MS = 150;
const buraco = (p: Amostra, q: Amostra) => q.t - p.t > BURACO_MS;
const seguidas = (l: Amostra[]) => l.every((x, i) => i === 0 || !buraco(l[i - 1], x));
/** Uma volta com menos do que isto da pista medida está incompleta: sem totais nem frases. */
const COBERTURA_MIN = 0.98;
/** Pistas (ou versões da pista) com comprimentos diferentes não se comparam metro a metro. */
const DIF_COMPRIMENTO = 0.01;
/** O tempo no fim dos dois ficheiros tem de bater com os tempos oficiais até aqui (ms). */
const FOLGA_OFICIAL_MS = 100;
/** Um pedal tocado menos do que isto (ms) não conta: é um toque, não uma travagem. */
const TOQUE_MS = 100;
/** Um pedal largado por menos do que isto (ms ou m) não acaba a travagem: é a mesma. */
const PAUSA_MS = 300;
const PAUSA_M = 20;
/** Só voltas de ritmo por defeito (a regra dos Pedais): fora as de saída e as de trânsito. */
const RITMO = 1.05;

export const mesmaPista = (a: number, b: number) => Math.abs(a - b) <= Math.max(a, b) * DIF_COMPRIMENTO;

/** 5 m até 7,5 km de pista; acima disso o que der uns 1500 pontos (o desenho não ganha nada). */
export const passoDaGrelha = (comprimentoM: number) => (comprimentoM <= 7500 ? 5 : Math.ceil(comprimentoM / 1500));

type Grelha = Canais & { t: Serie };

/** A volta em pontos à mesma distância (inteiros). A mudança é a da amostra anterior. A menos de
 *  um passo da primeira ou da última amostra (ou dos metros feitos num intervalo normal entre duas:
 *  a 300 km/h, com 10 pacotes por segundo, são mais do que um passo) vale essa, com o tempo
 *  acertado pela velocidade: a primeira pode vir metros depois da meta, e o tempo dela não é o da
 *  meta. */
export function amostrar(s: Amostra[], comprimentoM: number, passo: number): Grelha {
  const g: Grelha = { t: [], v: [], ac: [], tr: [], mu: [], vo: [] };
  const vo: Serie = [];
  const n = Math.floor(comprimentoM / passo) + 1;
  const folga = (x: Amostra) => Math.max(passo, (x.kmh / 3600) * BURACO_MS);
  let i = 0;
  for (let k = 0; k < n; k++) {
    const d = k * passo;
    while (i < s.length && s[i].d < d) i++;
    const q = s[i] ?? (i > 0 && d - s[i - 1].d <= folga(s[i - 1]) ? s[i - 1] : undefined);
    // Uma amostra mesmo ali vale por si.
    const p = q?.d === d ? q : i > 0 ? s[i - 1] : q && q.d <= folga(q) ? q : undefined;
    if (!p || !q || q.d - p.d > FALHA_M) {
      for (const c of [g.t, g.v, g.ac, g.tr, g.mu, vo]) c.push(null);
      continue;
    }
    const f = q.d > p.d ? Math.min(Math.max((d - p.d) / (q.d - p.d), 0), 1) : 0;
    const entre = (a: number, b: number) => Math.round(a + (b - a) * f);
    g.t.push(p === q && p.kmh > 0 ? Math.round(p.t + ((d - p.d) * 3600) / p.kmh) : entre(p.t, q.t));
    g.v.push(entre(p.kmh, q.kmh));
    g.ac.push(entre(p.acel * 100, q.acel * 100));
    g.tr.push(entre(p.trav * 100, q.trav * 100));
    g.mu.push(p.mudanca);
    vo.push(entre(p.vol * 100, q.vol * 100));
  }
  // Um volante sempre a zero não foi medido (há jogos que não o enviam): não se desenha.
  g.vo = vo.some((v) => v !== null && v !== 0) ? vo : null;
  return g;
}

/** Diferença acumulada: tempo da escolhida menos o da comparação, no mesmo metro de pista. */
export const diferencaAcumulada = (a: Serie, b: Serie): Serie =>
  a.map((x, i) => (x === null || b[i] == null ? null : x - (b[i] as number)));

/** Os bocados da pista sem amostras (m), incluindo o princípio e o fim. */
export function falhas(s: Amostra[], comprimentoM: number): [number, number][] {
  if (s.length === 0) return [[0, Math.round(comprimentoM)]];
  const out: [number, number][] = [];
  const junta = (a: number, b: number) => b - a > FALHA_M && out.push([Math.round(a), Math.round(b)]);
  junta(0, s[0].d);
  for (let i = 1; i < s.length; i++) junta(s[i - 1].d, s[i].d);
  junta(s[s.length - 1].d, comprimentoM);
  return out;
}

export const completa = (s: Amostra[], comprimentoM: number) =>
  falhas(s, comprimentoM).reduce((x, [a, b]) => x - (b - a), comprimentoM) >= comprimentoM * COBERTURA_MIN;

/** Há amostras em todo o troço, sem falhas? Conta também o intervalo onde cai cada ponta. */
function coberto(s: Amostra[], de: number, ate: number, falta = (p: Amostra, q: Amostra) => q.d - p.d > FALHA_M): boolean {
  if (s.length < 2 || s[0].d > de || s[s.length - 1].d < ate) return false;
  for (let i = Math.max(1, primeiroIndice(s, (x) => x.d >= de)); i < s.length; i++) {
    if (falta(s[i - 1], s[i])) return false;
    if (s[i].d >= ate) break;
  }
  return true;
}
/** Viu-se tudo o que se passou no troço? Num buraco cabe uma travagem ou o ponto mais lento. */
export const semBuracos = (s: Amostra[], de: number, ate: number) => coberto(s, de, ate, buraco);
/** A velocidade num metro da pista, ou null se ele cair num buraco. */
export const velocidadeVista = (s: Amostra[], d: number) => (semBuracos(s, d, d) ? velocidadeEm(s, d) : null);

/** Sem espalhar a lista em argumentos: uma volta pode ter 100 000 amostras. */
const extremo = (l: number[], f: (a: number, b: number) => number): number | null => (l.length ? l.reduce((a, b) => f(a, b)) : null);

const noTroco = (s: Amostra[], de: number, ate: number) =>
  s.slice(primeiroIndice(s, (x) => x.d >= de), primeiroIndice(s, (x) => x.d > ate));

/** O ponto mais lento do troço (m), ou null sem amostras. */
export function apiceNoTroco(s: Amostra[], t: { w0: number; w1: number }): number | null {
  const seg = noTroco(s, t.w0, t.w1);
  return seg.length ? seg.reduce((a, b) => (b.kmh < a.kmh ? b : a)).d : null;
}

type Zona = { de: number; ate: number; firme: number };

/** Os bocados seguidos em que `sim` (índices). Uma pausa de um instante não acaba o bocado (uma
 *  amostra com o travão a 5 % não é outra travagem). `firme`: onde começa a sério, depois dos
 *  toques que houver no princípio. Um bocado que não passa de toques não conta. */
function zonas(s: Amostra[], sim: (x: Amostra) => boolean): Zona[] {
  const out: Zona[] = [];
  // Até à amostra seguinte, mas nunca por cima de um buraco.
  const fim = ({ ate }: Zona) => (s[ate + 1] && !buraco(s[ate], s[ate + 1]) ? s[ate + 1] : s[ate]);
  const durou = (z: Zona) => fim(z).t - s[z.firme].t >= TOQUE_MS;
  s.forEach((x, i) => {
    if (!sim(x)) return;
    const z = out[out.length - 1];
    if (z && (i === z.ate + 1 || x.t - s[z.ate].t < PAUSA_MS || x.d - s[z.ate].d < PAUSA_M)) {
      if (i > z.ate + 1 && !durou(z)) z.firme = i;
      z.ate = i;
    } else out.push({ de: i, ate: i, firme: i });
  });
  return out.filter(durou);
}
const aTravar = (x: Amostra) => x.trav >= TRAVAO;
const aFundo = (x: Amostra) => x.acel >= ACEL_FUNDO;
const semFundo = (x: Amostra) => !aFundo(x);
/** Só levantou o pé se se viu tudo e não tocou no travão: um toque não é uma travagem, mas também não
 *  é só levantar o pé. */
const soLevantou = (l: Amostra[]) => seguidas(l) && !l.some(aTravar);
/** Entre dois metros viu-se tudo e nunca `sim` (mais do que um toque). */
const nunca = (s: Amostra[], de: number, ate: number, sim: (x: Amostra) => boolean) =>
  semBuracos(s, de, ate) && zonas(noTroco(s, de, ate), sim).length === 0;

/** O metro onde o bocado começa, ou null se não se viu começar. Com um toque colado ao princípio também
 *  não se diz: tanto pode ser já a travagem como não ser nada. */
const comeco = (s: Amostra[], z: Zona) => (z.de > 0 && z.firme === z.de && !buraco(s[z.de - 1], s[z.de]) ? s[z.de].d : null);

/** Quantos metros antes da travagem já não se ia a fundo (0: o travão veio logo a seguir ao
 *  acelerador). `null`: não se viu tudo, ou já vinha assim da curva anterior. */
function semIrAFundo(s: Amostra[], trava: number): number | null {
  let i = trava;
  while (i > 0 && semFundo(s[i - 1]) && !aTravar(s[i - 1]) && !buraco(s[i - 1], s[i])) i--;
  return i > 0 && aFundo(s[i - 1]) && !buraco(s[i - 1], s[i]) ? s[trava].d - s[i].d : null;
}

type Entrada = { pedal: Pedal | null; em: number | null; pe: number | null };

/** O que se fez aos pedais à entrada da curva e onde. `seg`: desde 100 m antes do troço; `ate`: o
 *  metro até onde a entrada pode começar. Só conta o que chega ao troço (o resto é da curva
 *  anterior); com mais do que uma travagem, ou começada ainda antes, não há um ponto que a diga.
 *  `tudo`: não há buracos no troço (com eles, só uma travagem que se viu é certa). */
function entrada(seg: Amostra[], troco: Amostra[], ate: number, tudo: boolean): Entrada {
  const daqui = (sim: (x: Amostra) => boolean) => zonas(seg, sim).filter((z) => seg[z.ate].d >= troco[0].d && seg[z.de].d <= ate);
  const onde = ([z, ...mais]: Zona[]) => (mais.length === 0 ? comeco(seg, z) : null);
  const travagens = daqui(aTravar);
  if (travagens.length) {
    const em = onde(travagens);
    return { pedal: "trava", em, pe: em === null ? null : semIrAFundo(seg, travagens[0].de) };
  }
  const nada = { pedal: null, em: null, pe: null };
  // Só levantou o pé se não tocou no travão em todo esse bocado, também antes do troço e depois do
  // ponto mais lento: numa chicane pode ter travado para o outro vértice.
  const levanta = daqui(semFundo);
  const de = Math.min(primeiroIndice(seg, (x) => x.d >= troco[0].d), ...levanta.map((z) => z.de));
  const fim = Math.max(primeiroIndice(seg, (x) => x.d > ate), ...levanta.map((z) => z.ate + 1));
  if (!tudo || !soLevantou(seg.slice(de, fim))) return nada;
  if (levanta.length) return { ...nada, pedal: "levanta", em: onde(levanta) };
  return { ...nada, pedal: troco.every(aFundo) ? "fundo" : null };
}

/** Numa curva que só o mapa tem, só conta o que começou e acabou ali: um pedal que já vinha assim
 *  é a saída da curva anterior, e um que assim continua pode ser a travagem da seguinte. Quem
 *  travou nesse pé levantado, mesmo antes do troço, não "só levantou". Nos dois casos não se diz o
 *  que fez, mas não foi a fundo (`continua`). `fim`: a última amostra com o pedal assim. */
function passagem(seg: Amostra[], troco: Amostra[], tudo: boolean): Entrada & { fim: number | null; continua?: true } {
  const nada = { pedal: null, em: null, pe: null, fim: null };
  if (tudo && troco.every(aFundo)) return { ...nada, pedal: "fundo" };
  const daqui = (sim: (x: Amostra) => boolean) => zonas(seg, sim).filter((z) => z.de > 0 && seg[z.ate].d >= troco[0].d);
  const largou = daqui(semFundo);
  const acabou = (z: Zona) => z.ate < seg.length - 1;
  const [travou, levantou] = [daqui(aTravar).filter(acabou), largou.filter(acabou)];
  const levanta = tudo && levantou.every((z) => soLevantou(seg.slice(z.de, z.ate + 1)));
  for (const [pedal, bocados] of [["trava", travou], ["levanta", levanta ? levantou : []]] as const) {
    if (bocados.length) return { ...nada, pedal, em: bocados.length === 1 ? comeco(seg, bocados[0]) : null, fim: bocados[bocados.length - 1].ate };
  }
  return largou.length ? { ...nada, continua: true } : nada;
}

/** O troço de uma curva numa sessão com os números oficiais (`trocosDasZonas`). */
export type TrocoMapa = Troco & {
  /** Só o mapa tem esta curva: o meio dela (m). */
  vertice?: number;
  /** De onde até onde os pedais são desta curva (m). Sem isto: de 100 m antes ao fim do troço. */
  pedais?: [number, number];
  /** As curvas do mapa que se fazem dentro desta. */
  com?: { curva: number; em: number }[];
};

const SEM_MEDIDA: LadoCurva = { pedal: null, travagemM: null, semFundoM: null, entradaKmh: null, vminKmh: null, saidaKmh: null, aceleracaoM: null, mudanca: null, ms: null };

/** Mede uma volta no troço de uma curva, nos mesmos metros para as duas voltas. As regras são as
 *  do Duelo e da app (travão a 10 %, a fundo a 90 %), com três diferenças, porque daqui saem
 *  frases: uma pausa de um instante não muda o ponto e um toque nunca o é, separa-se travar de só
 *  levantar o pé, e o que calha num buraco fica por medir. Cada medida vale por si: numa chicane pode não se
 *  chegar a fundo antes da curva seguinte (sem ponto de aceleração), mas a travagem mediu-se na
 *  mesma. `ate`: a entrada começa antes deste metro. `desde`: o acelerador a fundo que conta é o
 *  que ainda lá está neste metro, ou o seguinte. */
export function medirLado(s: Amostra[], t: TrocoMapa, ate?: number, desde = ate): LadoCurva {
  const lento = apiceNoTroco(s, t);
  if (lento === null || !coberto(s, t.w0, t.w1)) return SEM_MEDIDA;
  const [p0, p1] = t.pedais ?? [t.w0 - 100, t.w1];
  const seg = noTroco(s, p0, coberto(s, t.w1, p1) ? p1 : t.w1);
  const troco = noTroco(s, t.w0, t.w1);
  const tudo = semBuracos(s, t.w0, t.w1);
  const { pedal, em, pe, fim, continua } = t.vertice === undefined
    ? { ...entrada(seg, troco, ate ?? lento, tudo), fim: primeiroIndice(seg, (x) => x.d >= lento), continua: undefined }
    : passagem(seg, troco, tudo);
  // Num buraco antes da travagem cabe outra: a que se vê já não é de certeza a primeira.
  const visto = em !== null && semBuracos(s, Math.min(t.w0, em), em);
  // Só há ponto de aceleração se se viu tudo até lá, e passar de não ir a fundo para ir.
  const fundo = fim === null ? undefined : zonas(seg.slice(fim), aFundo).map((z) => ({ de: fim + z.de, ate: fim + z.ate, firme: fim + z.firme }))
    .find((z) => seg[z.ate].d >= (desde ?? 0));
  const acelera = fundo && comeco(seg, fundo) !== null && semFundo(seg[fundo.de - 1]) && seguidas(seg.slice(Math.min(fim as number, fundo.de - 1), fundo.de + 1));
  const mudancas = troco.map((x) => x.mudanca).filter((x) => x > 0);
  const r = (v: number | null) => (v === null ? null : Math.round(v));
  return {
    pedal,
    travagemM: visto ? r(em) : null,
    semFundoM: visto ? r(pe) : null,
    entradaKmh: r(velocidadeVista(s, t.w0)),
    vminKmh: tudo ? r(extremo(troco.map((x) => x.kmh), Math.min)) : null,
    saidaKmh: r(velocidadeVista(s, t.w1)),
    aceleracaoM: acelera && pedal !== "fundo" ? r(seg[fundo.de].d) : null,
    mudanca: tudo ? extremo(mudancas, Math.min) : null,
    ms: tempoNoTroco(s, t.w0, t.w1),
    ...(continua ? { continua } : {}),
  };
}

/** Só reta: ninguém trava nem perde 20 km/h (o que faz uma curva para a app). Sem isto, uma curva
 *  sem medidas no meio passava por reta e ficava com as culpas dela. */
export function semCurva(s: Amostra[], de: number, ate: number): boolean {
  const seg = noTroco(s, de, ate);
  let pico = 0;
  return zonas(seg, aTravar).length === 0 && seg.every((x) => x.kmh >= (pico = Math.max(pico, x.kmh)) - QUEDA_KMH);
}

/** Tempo entre dois metros da pista (ms), ou null se faltarem amostras. */
export function tempoNoTroco(s: Amostra[], de: number, ate: number): number | null {
  if (!coberto(s, de, ate)) return null;
  const [t0, t1] = [tempoEm(s, de), tempoEm(s, ate)];
  return t0 === null || t1 === null ? null : Math.round(t1 - t0);
}

/** As duas voltas no mesmo troço. Numa chicane medida como uma só curva, uma pode ser mais lenta no
 *  primeiro vértice e a outra no segundo: a entrada das duas vai até ao mais adiantado, e o
 *  acelerador que conta é o primeiro em que vão as duas a fundo nos mesmos metros. */
function medirPar(a: Amostra[], b: Amostra[], t: TrocoMapa): [LadoCurva, LadoCurva] {
  const ate = Math.max(apiceNoTroco(a, t) ?? 0, apiceNoTroco(b, t) ?? 0);
  let desde = t.vertice === undefined ? ate : 0;
  for (;;) {
    const [la, lb] = [medirLado(a, t, ate, desde), medirLado(b, t, ate, desde)];
    const mais = Math.max(la.aceleracaoM ?? 0, lb.aceleracaoM ?? 0);
    if (mais <= desde) return soComparaveis(a, b, la, lb, t);
    desde = mais;
  }
}

/** Antes deste metro e depois do ponto mais lento dela, a volta já tinha ido a fundo? Se nesse ponto já
 *  lá ia, isso ainda era a reta antes da curva. */
function jaFoiAFundo(s: Amostra[], t: TrocoMapa, ate: number): boolean {
  const lento = primeiroIndice(s, (x) => x.d >= (apiceNoTroco(s, t) ?? ate));
  return zonas(s.slice(Math.max(lento - 1, 0), primeiroIndice(s, (x) => x.d >= ate)), aFundo).some((z) => z.de > 0);
}

/** "X m mais cedo" ou "mais tarde" só é verdade se, nesses X metros, uma das voltas já o fazia e a
 *  outra ainda não. Quem trava para os dois vértices de uma chicane e quem trava uma só vez não se
 *  comparam pelo segundo: aí nenhuma das duas fica com o metro. Nem quem foi a fundo cedo de mais,
 *  levantou e só voltou a fundo depois da outra: não acelerou mais tarde do que ela. */
function soComparaveis(a: Amostra[], b: Amostra[], la: LadoCurva, lb: LadoCurva, t: TrocoMapa): [LadoCurva, LadoCurva] {
  const sao = (x: number | null, y: number | null, certo: (primeiro: Amostra[], segundo: Amostra[], de: number, ate: number) => boolean) =>
    x === null || y === null || x === y || (x < y ? certo(a, b, x, y) : certo(b, a, y, x));
  const pedal = la.pedal === "trava" ? aTravar : semFundo;
  const entrada = la.pedal !== lb.pedal || sao(la.travagemM, lb.travagemM, (_, segundo, de, ate) => nunca(segundo, de, ate, pedal));
  // A primeira ainda vai a fundo quando a outra lá chega: é o ponto que `medirPar` escolhe.
  const saida = sao(la.aceleracaoM, lb.aceleracaoM, (primeiro, segundo, de, ate) =>
    semBuracos(primeiro, de, ate) && nunca(segundo, de, ate, aFundo) && !jaFoiAFundo(segundo, t, ate));
  const so = (l: LadoCurva): LadoCurva =>
    ({ ...l, ...(entrada ? {} : { travagemM: null, semFundoM: null }), ...(saida ? {} : { aceleracaoM: null }) });
  return [so(la), so(lb)];
}

/** As curvas das duas voltas, pela ordem na pista. */
export function curvasLadoALado(a: Amostra[], b: Amostra[] | null, trocos: TrocoMapa[]): CurvaAvancada[] {
  return [...trocos].sort((x, y) => x.w0 - y.w0).map((t) => {
    const [la, lb] = b ? medirPar(a, b, t) : [medirLado(a, t), null];
    return {
      curva: t.curva, w0: Math.round(t.w0), w1: Math.round(t.w1), soNoMapa: t.vertice !== undefined, com: t.com ?? [],
      apice: Math.round(t.vertice ?? apiceNoTroco(a, t) ?? (b && apiceNoTroco(b, t)) ?? (t.w0 + t.w1) / 2),
      a: la, b: lb, difMs: lb && la.ms !== null && lb.ms !== null ? la.ms - lb.ms : null,
    };
  });
}

/** Números da volta toda, em percentagem do tempo. `null` numa volta incompleta (um total sobre
 *  metade da pista enganava). Passagens de caixa: cada troca de mudança, sem contar o ponto morto
 *  a meio. */
export function numerosDaVolta(s: Amostra[], comprimentoM: number): NumerosVolta | null {
  if (s.length < 2 || !completa(s, comprimentoM)) return null;
  let [total, fundo, travar, sem, passagens] = [0, 0, 0, 0, 0];
  let mudanca = 0;
  for (let i = 0; i < s.length; i++) {
    if (s[i].mudanca !== 0 && s[i].mudanca !== mudanca) {
      if (mudanca !== 0) passagens++;
      mudanca = s[i].mudanca;
    }
    if (i + 1 === s.length || s[i + 1].d - s[i].d > FALHA_M) continue;
    const dt = s[i + 1].t - s[i].t;
    total += dt;
    if (s[i].acel >= ACEL_FUNDO) fundo += dt;
    if (s[i].trav >= TRAVAO) travar += dt;
    if (s[i].acel < TRAVAO && s[i].trav < TRAVAO) sem += dt;
  }
  if (total <= 0) return null;
  const pct = (x: number) => Math.round((x / total) * 100);
  return { vmaxKmh: Math.round(extremo(s.map((x) => x.kmh), Math.max) as number), aFundoPct: pct(fundo), aTravarPct: pct(travar), semPedaisPct: pct(sem), passagens };
}

type VoltaComMedidas = { valida: boolean; tempo_ms: number | null; corner_metrics: MedidaTroco[] };

/** Os troços das curvas da sessão, os mesmos para qualquer par de voltas: assim a curva 8 é
 *  sempre o mesmo bocado de pista. São os da volta com mais curvas medidas (empate: a válida mais
 *  rápida). A volta que serviu de referência ao engenheiro, muitas vezes a melhor, não as tem. */
export function trocosComuns(voltas: VoltaComMedidas[], comprimentoM: number): Troco[] {
  const ritmo = (v: VoltaComMedidas) => (v.valida && v.tempo_ms ? v.tempo_ms : Infinity);
  const ordenadas = [...voltas].sort((a, b) => (ritmo(a) === ritmo(b) ? 0 : ritmo(a) - ritmo(b)));
  return trocosDaSessao([], ordenadas.map((v) => v.corner_metrics), comprimentoM);
}

/** Uma curva que só o mapa tem conta de 50 m antes a 100 m depois do meio dela, como em
 *  `zonasDaSessao`, e nunca com menos de 10 m para cada lado. */
const ANTES_M = 50;
const DEPOIS_M = 100;
const MEIO_M = 10;
/** A menos disto de uma curva medida (ou dentro dela), faz-se com ela. */
const JUNTO_M = 20;

/** Os troços de uma sessão com os números oficiais, a partir das zonas que a página simples e o
 *  debrief usam (`zonasDaSessao`): todas as curvas do circuito, pela ordem na pista e sem contar
 *  o mesmo metro duas vezes. As medidas ficam com o troço do Duelo; as que só o mapa tem, com a
 *  pista que sobra à volta delas. Sem lugar, vão juntas com a vizinha (na 1 de Sakhir o
 *  acelerador costuma só chegar ao fundo já depois da 2). */
export function trocosDasZonas(zonasM: ZonaCurva[], comprimentoM: number): TrocoMapa[] {
  const medidas = zonasM.filter((z) => z.vertice === undefined);
  const com = new Map<number, { curva: number; em: number }[]>();
  const soltas: { curva: number; v: number }[] = [];
  for (const { n, vertice: v } of zonasM) {
    if (v === undefined) continue;
    const longe = (m: ZonaCurva) => Math.max(m.de - v, v - m.ate, 0);
    const vizinha = medidas.reduce<ZonaCurva | null>((a, m) => (!a || longe(m) < longe(a) ? m : a), null);
    if (vizinha && longe(vizinha) < JUNTO_M) com.set(vizinha.n, [...(com.get(vizinha.n) ?? []), { curva: n, em: Math.round(v) }]);
    else soltas.push({ curva: n, v });
  }
  soltas.sort((a, b) => a.v - b.v);
  const doDuelo = trocosDasMedidas(medidas.map((z) => ({ curva: z.n, travagem_m: z.de, aceleracao_m: z.ate })), comprimentoM);
  const daSessao = doDuelo.map((t): TrocoMapa => {
    const zona = medidas.find((z) => z.n === t.curva) as ZonaCurva;
    return {
      ...t,
      w0: Math.max(t.w0, ...soltas.filter((x) => x.v < zona.de).map((x) => x.v + MEIO_M)),
      w1: Math.min(t.w1, ...soltas.filter((x) => x.v > zona.ate).map((x) => x.v - MEIO_M)),
      // Os pedais procuram-se onde sempre: o acelerador a fundo desta curva pode vir já na outra.
      pedais: [t.w0 - 100, t.w1],
      ...(com.has(t.curva) ? { com: com.get(t.curva) } : {}),
    };
  });
  const doMapa = soltas.map(({ curva, v }, i): TrocoMapa => {
    const antes = Math.max(0, i > 0 ? (soltas[i - 1].v + v) / 2 : 0, ...daSessao.filter((t) => t.w1 <= v).map((t) => t.w1));
    const depois = Math.min(comprimentoM - MARGEM_FIM_M, i + 1 < soltas.length ? (v + soltas[i + 1].v) / 2 : Infinity, ...daSessao.filter((t) => t.w0 >= v).map((t) => t.w0));
    const w0 = Math.max(antes, v - ANTES_M);
    return { curva, w0, w1: Math.min(depois, v + DEPOIS_M), vertice: v, pedais: [Math.max(antes, w0 - 100), Math.min(depois, v + DEPOIS_M)] };
  });
  return [...daSessao, ...doMapa].filter((t) => t.w1 > t.w0).sort((a, b) => a.w0 - b.w0);
}

/** Os troços para um par de voltas, e se os números são os da sessão (os do mapa). `s`: a volta
 *  onde se procuram as curvas se a sessão não tiver medidas. Sem os números oficiais (sessões
 *  antigas, outros jogos), só as curvas que a app mediu. */
export function trocosDoPar(
  voltas: (VoltaComMedidas & Parameters<typeof escolherMapa>[0][number])[], s: Amostra[], comprimentoM: number, oficiais: boolean,
): { trocos: TrocoMapa[]; daSessao: boolean } {
  const mapa = escolherMapa(voltas)?.mapa ?? null;
  const daSessao = trocosComuns(voltas, comprimentoM);
  const base = daSessao.length ? { trocos: daSessao, daSessao: true } : trocosDaVolta(s, comprimentoM, mapa);
  if (!oficiais || !base.daSessao) return base;
  // Uma sessão só com a volta de referência não tem medidas: valem as desta volta (sem um ponto
  // claro, o troço todo).
  const zonasM = daSessao.length ? zonasDaSessao(voltas) : zonasDasCurvas([{
    corner_metrics: base.trocos.map((t) => {
      const m = medirLado(s, t);
      return { curva: t.curva, travagem_m: m.travagemM ?? t.w0, aceleracao_m: m.aceleracaoM ?? t.w1 };
    }),
  }], mapa);
  const trocos = trocosDasZonas(zonasM, comprimentoM);
  return trocos.length ? { trocos, daSessao: true } : base;
}

/** O contorno do mapa com o metro de pista de cada ponto. A app não o guarda: os pontos estão a
 *  uns 10 m uns dos outros e o primeiro pode vir até 80 m depois da meta. Mede-se ao longo do
 *  contorno, à escala do comprimento da pista, e acerta-se pelas curvas, que têm lugar no mapa e
 *  metro medido (`apices`: número da curva → m). */
export function mapaPorDistancia(mapa: Mapa, comprimentoM: number, apices: Map<number, number>): MapaAvancado {
  const { largura, altura, contorno } = desenho(mapa);
  const pts = contorno.split(" ").map((p) => p.split(",").map(Number) as [number, number]);
  const m = metrosDoContorno(mapa, comprimentoM);
  const desvios = mapa.curvas
    .flatMap(([n, x, z]) => {
      const apice = apices.get(n);
      return apice === undefined ? [] : [volta(apice - m[pontoPerto(mapa.pts, x, z)], comprimentoM)];
    })
    .sort((a, b) => a - b);
  const desvio = desvios.length ? desvios[desvios.length >> 1] : 0;
  const d = m.map((x) => (((x + desvio) % comprimentoM) + comprimentoM) % comprimentoM);
  // Começa no ponto mais perto da meta, para os metros crescerem sempre.
  const i0 = d.indexOf(Math.min(...d));
  const roda = <T>(l: T[]) => [...l.slice(i0), ...l.slice(0, i0)];
  return { largura, altura, pts: roda(pts), d: roda(d).map((x) => Math.round(x)) };
}

/** Uma distância à volta da pista, entre menos meia pista e meia pista. */
const volta = (d: number, L: number) => d - L * Math.round(d / L);

/** Cada ponto do contorno em metros de pista, à escala do comprimento dela (o contorno é fechado). */
function metrosDoContorno({ pts }: Mapa, comprimentoM: number): number[] {
  const acc = aoLongo([...pts, pts[0]]);
  const perimetro = acc.pop() as number;
  return acc.map((x) => (perimetro > 0 ? (x * comprimentoM) / perimetro : x));
}

/** Sem medidas por curva na sessão, as curvas encontram-se na própria volta. Se cada uma calhar
 *  em cima de uma só curva do mapa (a menos de 120 m), fica com o número dela; senão contam-se
 *  1, 2, 3… e diz-se que não são os números do mapa. */
export function trocosDaVolta(s: Amostra[], comprimentoM: number, mapa: Mapa | null): { trocos: Troco[]; daSessao: boolean } {
  const trocos = trocosDetetados(s, comprimentoM);
  if (!mapa || mapa.curvas.length === 0 || trocos.length === 0) return { trocos, daSessao: false };
  const m = metrosDoContorno(mapa, comprimentoM);
  const doMapa = mapa.curvas.map(([n, x, z]) => ({ n, d: m[pontoPerto(mapa.pts, x, z)] }));
  const numeros = trocos.map((t) => {
    const a = apiceNoTroco(s, t) ?? t.w0;
    const perto = doMapa
      .map((c) => ({ n: c.n, longe: Math.abs(volta(c.d - a, comprimentoM)) }))
      .sort((x, y) => x.longe - y.longe)[0];
    return perto.longe <= 120 ? perto.n : null;
  });
  if (numeros.some((n) => n === null) || new Set(numeros).size !== numeros.length) return { trocos, daSessao: false };
  return { trocos: trocos.map((t, i) => ({ ...t, curva: numeros[i] as number })), daSessao: true };
}

/** As duas telemetrias acabam com a mesma diferença que os tempos oficiais? Se não, alguma
 *  coisa ficou por gravar: não se tiram conclusões. Sem os dois tempos oficiais não se verifica. */
export function bateCerto(dif: Serie, totalMs: number | null): boolean {
  if (totalMs === null) return true;
  for (let i = dif.length - 1; i >= Math.floor(dif.length * COBERTURA_MIN); i--) {
    const v = dif[i];
    if (v !== null) return Math.abs(v - totalMs) <= FOLGA_OFICIAL_MS;
  }
  return false;
}

export type VoltaDaLista = { id: string; numero: number; tempo_ms: number | null; valida: boolean; ficheiro_storage: string | null };

const comTempo = (v: VoltaDaLista) => v.valida && !!v.tempo_ms && v.tempo_ms > 0 && !!v.ficheiro_storage;

/** Voltas da sessão que servem de comparação (válidas, com tempo e telemetria), as mais rápidas
 *  primeiro; empate: a que fez o tempo primeiro. */
export const servemDeComparacao = (voltas: VoltaDaLista[]) =>
  voltas.filter(comTempo).sort((a, b) => (a.tempo_ms as number) - (b.tempo_ms as number) || a.numero - b.numero);

/** O par que abre: a volta mais recente que não seja a melhor contra a melhor. Prefere voltas de
 *  ritmo; sem elas, outra válida; sem elas, qualquer uma com telemetria. Uma só volta: ela sozinha
 *  (`b` a null; quem chama procura noutra sessão). */
export function parPorDefeito(voltas: VoltaDaLista[]): { a: string; b: string | null } | null {
  const [melhor] = servemDeComparacao(voltas);
  const recentes = voltas.filter((v) => v.ficheiro_storage && v.id !== melhor?.id).sort((x, y) => y.numero - x.numero);
  if (!melhor) return recentes.length ? { a: recentes[0].id, b: null } : null;
  const validas = recentes.filter(comTempo);
  const a = validas.find((v) => (v.tempo_ms as number) <= (melhor.tempo_ms as number) * RITMO) ?? validas[0] ?? recentes[0];
  return a ? { a: a.id, b: melhor.id } : { a: melhor.id, b: null };
}

/** A condição da sessão como a base de dados a compara (`duelo_opcoes`). `null`: não se sabe. */
export function condicaoCrua(condicoes: unknown): { campo: "condicao" | "inicio"; valor: string } | null {
  if (!condicoes || typeof condicoes !== "object" || Array.isArray(condicoes)) return null;
  for (const campo of ["condicao", "inicio"] as const) {
    const v = (condicoes as Record<string, unknown>)[campo];
    if (typeof v === "string" && v !== "") return { campo, valor: v.toLowerCase().slice(0, 30) };
  }
  return null;
}

/** Média de combustível e de desgaste por volta, por composto (só com o que foi medido). */
export type Consumo = { lap_id: string; combustivel_kg: number | null; desgaste_pct: number | null; composto: number | null };
export function mediasPorComposto(linhas: Consumo[]): { composto: number | null; voltas: number; kg: number | null; pct: number | null }[] {
  const grupos = new Map<number | null, Consumo[]>();
  for (const l of linhas) grupos.set(l.composto, [...(grupos.get(l.composto) ?? []), l]);
  const media = (v: (number | null)[]) => {
    const ok = v.filter((x): x is number => x !== null);
    return ok.length ? ok.reduce((a, b) => a + b, 0) / ok.length : null;
  };
  return [...grupos].map(([composto, g]) => ({
    composto, voltas: g.length, kg: media(g.map((x) => x.combustivel_kg)), pct: media(g.map((x) => x.desgaste_pct)),
  }));
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
export const idDeVolta = (v: string | null): string | null => (v && UUID.test(v.toLowerCase()) ? v.toLowerCase() : null);

/** "s:<uuid>" do pedido, "r:<carro>-<volta>" para um rival da mesma volta, ou null. */
export function lerReferencia(v: string | null): Referencia | null {
  if (v?.startsWith("r:")) return lerRival(v.slice(2)) ? { origem: "r", id: v.slice(2) } : null;
  const [, origem, id] = /^([smeo]):([0-9a-f-]{36})$/i.exec(v ?? "") ?? [];
  const ok = idDeVolta(id ?? null);
  return ok ? { origem: origem.toLowerCase() as "s" | "m" | "e" | "o", id: ok } : null;
}

/** No máximo `maximo` pedidos por `janelaMs` a cada piloto: devolve 0 se pode, ou quantos ms
 *  faltam para poder outra vez. Na memória desta instância do servidor: trava quem carrega sem
 *  parar; não é um limite global. */
export function criarLimite(maximo: number, janelaMs: number, agora: () => number = Date.now) {
  const pedidos = new Map<string, number[]>();
  return (quem: string): number => {
    const t = agora();
    if (pedidos.size > 5000) for (const [k, v] of pedidos) if (v[v.length - 1] <= t - janelaMs) pedidos.delete(k);
    const meus = (pedidos.get(quem) ?? []).filter((x) => x > t - janelaMs);
    if (meus.length >= maximo) return meus[0] + janelaMs - t;
    pedidos.set(quem, [...meus, t]);
    return 0;
  };
}
