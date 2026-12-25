/** "O que o engenheiro vê" (modo avançado): no máximo 3 frases, da maior perda para a menor,
 *  escolhidas por regras a partir do que se mediu nas duas voltas. Sem IA.
 *
 *  Uma frase só existe com perda clara (0,05 s ou mais no troço) e com prova medida. Diz o que é
 *  diferente e quanto custa; nunca diz a causa. Uma perda sem prova, ou um troço sem telemetria,
 *  diz-se tal e qual. Limites provisórios, a afinar com voltas reais. */
import { FALHA_M, semBuracos, semCurva, tempoNoTroco, velocidadeVista } from "./avancado.ts";
import { centesimas, nomeDaCurva, type CurvaAvancada, type Frase, type LadoCurva, type Pedal } from "./avancado-grafico.ts";
import { segundosSemSinal, type Sep } from "./tempos.ts";
import { primeiroIndice, type Amostra } from "./volta-ficheiro.ts";

export const PERDA_MIN_MS = 50;
const MAX_FRASES = 3;
const MAX_PROVAS = 2;
/** A partir daqui a diferença conta como clara (o mesmo ponto de travagem do Duelo: 5 m). Uma
 *  volta travar onde a outra não trava é sempre clara. */
const LIMITE = {
  travagem: 5, levanta: 5, semFundo: 10, entrada: 5, vmin: 3, saida: 3, aceleracao: 10, entradaReta: 3, vmax: 3, pedal: 0.25,
};
/** Uma reta mais curta do que isto não diz nada por si. */
const RETA_MIN_M = 100;
/** Uma curva a fundo tão perto do princípio de uma reta é a curva que vem antes dela: a reta a
 *  seguir à 3 de Sakhir começa a medir-se 17 m antes do meio da 3. */
const LOGO_M = 50;

/** Diferença medida (a escolhida menos a comparação): metros ou km/h. No `pedal`, o que cada
 *  volta fez (`pedais`: a escolhida, a comparação) e −1 se a escolhida é a que perde velocidade. */
export type Prova = { tipo: keyof typeof LIMITE; valor: number; pedais?: [Pedal, Pedal] };
/** Um bocado da volta, de uma ponta à outra: as curvas e o que fica entre elas. */
export type Facto = {
  /** `reta`: entre duas curvas só com reta. `entre`: o resto (uma curva que nem o mapa tem, ou
   *  curto). */
  tipo: "curva" | "reta" | "entre";
  /** A curva, ou a última antes (`null`: desde a meta), e a seguinte (`null`: até à meta). */
  curva: number | null;
  seguinte: number | null;
  /** O nome da curva como nos botões, na tabela e no mapa ("1+2"); vazio desde a meta. */
  nome: string;
  de: number;
  ate: number;
  /** `null`: falta telemetria no troço, ou em parte dele. */
  difMs: number | null;
  provas: Prova[];
};

/** Travar mais cedo, levar menos velocidade e acelerar mais tarde: o lado que custa tempo. */
const custa = (p: Prova) => (p.tipo === "aceleracao" || p.tipo === "semFundo" ? p.valor > 0 : p.valor < 0);
const ORDEM: Prova["tipo"][] = ["pedal", "semFundo", "entrada", "travagem", "levanta", "vmin", "aceleracao", "saida", "entradaReta", "vmax"];
const FORCA: Record<Pedal, number> = { fundo: 0, levanta: 1, trava: 2 };

/** Metros entre a amostra onde algo começou e a anterior: com o jogo a 20 pacotes por segundo são
 *  uns 4 m a 300 km/h, e uma diferença de travagem mais pequena do que isso não é medida, é ruído.
 *  O metro vem arredondado: procura-se a amostra mais perto dele, senão metade das vezes calhava na
 *  seguinte. */
function malha(s: Amostra[], d: number): number {
  let i = primeiroIndice(s, (x) => x.d >= d);
  if (i > 0 && (i === s.length || d - s[i - 1].d < s[i].d - d)) i--;
  return i > 0 ? s[i].d - s[i - 1].d : 0;
}

type Candidata = { p: Prova; limite: number };

/** As provas que passam o limite, no máximo duas: a mais forte das que custam tempo e, depois
 *  dela, a mais forte das outras. Sem nenhuma que custe tempo, não há prova. */
function escolher(todas: Candidata[]): Prova[] {
  const claras = todas
    .filter((x) => Math.abs(x.p.valor) >= x.limite)
    .sort((a, b) => Math.abs(b.p.valor) / b.limite - Math.abs(a.p.valor) / a.limite)
    .map((x) => x.p);
  const principal = claras.find(custa);
  if (!principal) return [];
  return [principal, ...claras.filter((p) => p !== principal)]
    .slice(0, MAX_PROVAS)
    .sort((x, y) => ORDEM.indexOf(x.tipo) - ORDEM.indexOf(y.tipo));
}

const prova = (tipo: Prova["tipo"], x: number | null, y: number | null, ruido = 0): Candidata[] =>
  x === null || y === null ? [] : [{ p: { tipo, valor: x - y }, limite: Math.max(LIMITE[tipo], ruido) }];

/** Os pedais à entrada: metros de diferença só se as duas voltas fizeram o mesmo; senão, o que
 *  cada uma fez. Quem trava nos mesmos metros pode ter largado o acelerador muito antes. */
function provaDosPedais(a: LadoCurva, b: LadoCurva, ruido: (x: number | null, y: number | null) => number): Candidata[] {
  if (!a.pedal || !b.pedal) return [];
  if (a.pedal !== b.pedal) {
    return [{ p: { tipo: "pedal", valor: Math.sign(FORCA[b.pedal] - FORCA[a.pedal]), pedais: [a.pedal, b.pedal] }, limite: LIMITE.pedal }];
  }
  const r = ruido(a.travagemM, b.travagemM);
  return a.pedal === "fundo" ? [] : [
    ...prova(a.pedal === "trava" ? "travagem" : "levanta", a.travagemM, b.travagemM, r),
    ...prova("semFundo", a.semFundoM, b.semFundoM, r),
  ];
}

/** Uma curva que só o mapa tem conta como curva se alguém lá travou ou levantou o pé (mesmo que só
 *  volte a fundo depois do troço); feita a fundo, faz parte da reta. */
const contaComoCurva = (c: CurvaAvancada) =>
  !c.soNoMapa || [c.a, c.b].some((l) => l?.pedal === "trava" || l?.pedal === "levanta" || l?.continua);

const numeros = (c: CurvaAvancada) => [c.curva, ...c.com.map((x) => x.curva)];

/** A volta toda em troços, pela ordem na pista, com o que cada um custou e as provas claras. Entre
 *  duas curvas, o que não é reta parte-se pelas curvas do mapa que lá houver: medem-se na mesma.
 *  `passoB`: de quantos em quantos metros se mediu a comparação, se for mais do que as amostras dela
 *  mostram (o traçado de um rival vem de 5 em 5 m). */
export function analisar(a: Amostra[], b: Amostra[], todas: CurvaAvancada[], comprimentoM: number, passoB = 0): Facto[] {
  const curvas = todas.filter(contaComoCurva);
  const out: Facto[] = [];
  const ruido = (x: number | null, y: number | null) => (x === null || y === null ? 0 : malha(a, x) + Math.max(malha(b, y), passoB));
  const km = (v: number | null) => (v === null ? null : Math.round(v));

  const deCurva = (c: CurvaAvancada) => {
    // Sem saber dos pedais numa curva do mapa, o ponto mais lento pode já ser da curva seguinte.
    const daCurva = !c.soNoMapa || !!(c.a.pedal && c.b?.pedal);
    out.push({
      tipo: "curva", curva: c.curva, nome: nomeDaCurva(c), seguinte: null, de: c.w0, ate: c.w1, difMs: c.difMs,
      provas: c.b ? escolher([
        ...provaDosPedais(c.a, c.b, ruido),
        ...prova("entrada", c.a.entradaKmh, c.b.entradaKmh),
        ...(daCurva ? prova("vmin", c.a.vminKmh, c.b.vminKmh) : []),
        ...prova("saida", c.a.saidaKmh, c.b.saidaKmh),
        ...prova("aceleracao", c.a.aceleracaoM, c.b.aceleracaoM, ruido(c.a.aceleracaoM, c.b.aceleracaoM)),
      ]) : [],
    });
  };
  const entre = (antes: CurvaAvancada | null, depois: CurvaAvancada | null, aFundo: CurvaAvancada[]) => {
    const [r0, r1] = [antes?.w1 ?? 0, depois?.w0 ?? comprimentoM];
    // Na meta, da primeira à última amostra que as duas voltas têm, se estiverem perto dela.
    const de = Math.max(r0, a[0]?.d ?? 0, b[0]?.d ?? 0);
    const ate = Math.min(r1, a[a.length - 1]?.d ?? 0, b[b.length - 1]?.d ?? 0);
    if (r1 - r0 < 1) return;
    const doMapa = aFundo.filter((c) => c.w0 >= r0 && c.w1 <= r1);
    const reta = ate - de >= RETA_MIN_M && semCurva(a, de, ate) && semCurva(b, de, ate);
    if (!reta && doMapa.length) return percorre(antes, doMapa, depois, []);
    const todo = de - r0 <= FALHA_M && r1 - ate <= FALHA_M;
    const [ta, tb] = todo ? [tempoNoTroco(a, de, ate), tempoNoTroco(b, de, ate)] : [null, null];
    const maxima = (s: Amostra[]) => !semBuracos(s, de, ate) ? null : s.slice(primeiroIndice(s, (x) => x.d >= de), primeiroIndice(s, (x) => x.d > ate))
      .reduce<number | null>((m, x) => (m === null || x.kmh > m ? x.kmh : m), null);
    // A última curva do circuito antes da reta, contando as que se fazem a fundo logo ali.
    const curva = antes && Math.max(...[antes, ...doMapa.filter((c) => c.apice < r0 + LOGO_M)].flatMap(numeros));
    out.push({
      tipo: reta ? "reta" : "entre", curva, nome: String(curva ?? ""), seguinte: depois && Math.min(...numeros(depois)),
      de: Math.round(de), ate: Math.round(ate), difMs: ta === null || tb === null ? null : ta - tb,
      provas: reta ? escolher([
        ...prova("entradaReta", km(velocidadeVista(a, de)), km(velocidadeVista(b, de))),
        ...prova("vmax", km(maxima(a)), km(maxima(b))),
      ]) : [],
    });
  };
  function percorre(antes: CurvaAvancada | null, lista: CurvaAvancada[], depois: CurvaAvancada | null, aFundo: CurvaAvancada[]) {
    lista.forEach((c, i) => {
      entre(lista[i - 1] ?? antes, c, aFundo);
      deCurva(c);
    });
    entre(lista[lista.length - 1], depois, aFundo);
  }
  // Sem curvas (uma oval) a volta toda não é uma reta: não há troços que dizer.
  if (curvas.length) percorre(null, curvas, null, todas.filter((c) => !contaComoCurva(c)));
  return out;
}

type Medido = Facto & { difMs: number };
const perde = (f: Facto): f is Medido => f.difMs !== null && f.difMs >= PERDA_MIN_MS;
const maior = (l: Medido[]) => l.reduce<Medido | null>((m, f) => (!m || f.difMs > m.difMs ? f : m), null);

/** O que dá frase: perda clara e com prova, no máximo três, da maior para a menor. */
export const claros = (todos: Facto[]): Medido[] =>
  todos.filter(perde).filter((f) => f.provas.length > 0).sort((x, y) => y.difMs - x.difMs).slice(0, MAX_FRASES);

type Par = { menos: string; mais: string };
export type TextosFrases = {
  curva: string; reta: string; retaMeta: string; e: string;
  travagem: Par; levanta: Par; semFundo: Par; entrada: Par; vmin: Par; saida: Par; aceleracao: Par; entradaReta: Par; vmax: Par;
  pedal: { tu: Record<Pedal, string>; outra: Record<Pedal, string> };
};

/** Os factos em texto: "Curva 8: travas 14 m mais cedo e sais 9 km/h mais devagar. Custa 0,29 s." */
export function frases(lista: Medido[], t: TextosFrases, sep: Sep): Frase[] {
  const texto = (p: Prova) =>
    p.tipo === "pedal" ? (p.pedais ? `${t.pedal.tu[p.pedais[0]]} ${t.pedal.outra[p.pedais[1]]}` : "")
      : t[p.tipo][p.valor < 0 ? "menos" : "mais"].replace("{x}", String(Math.abs(p.valor)));
  return lista.map((f) => {
    const modelo = f.tipo === "curva" ? t.curva : f.curva === null ? t.retaMeta : t.reta;
    return {
      texto: modelo.replace("{n}", f.nome).replace("{provas}", f.provas.map(texto).join(t.e)).replace("{s}", centesimas(f.difMs, sep)),
      de: f.de, ate: f.ate, curva: f.tipo === "curva" ? f.curva : null, ms: f.difMs,
    };
  });
}

export type TextosResumo = {
  mais: string; menos: string; igual: string; semPerda: string; ganho: string;
  /** Uma perda sem nada que a mostre, uma perda onde não se mediram curvas e um troço sem
   *  telemetria. */
  semProva: string; semCurvas: string; semMedida: string; resto: string;
  lugares: { curva: string; reta: string; retaMeta: string; entre: string; daMeta: string; ateMeta: string };
};

/** A frase de cima: quanto mais lenta ou mais rápida foi, pelos tempos oficiais. */
export function resumo(totalMs: number, a: string, b: string, t: TextosResumo, sep: Sep): string {
  const modelo = totalMs > 0 ? t.mais : totalMs < 0 ? t.menos : t.igual;
  const texto = modelo.replace("{a}", () => a).replace("{b}", () => b).replace("{s}", segundosSemSinal(totalMs, sep));
  // Em pt-BR a data já acaba em ponto ("23 de dez."): não se põe outro.
  return texto.charAt(0).toLocaleUpperCase() + texto.slice(1).replace(/\.\.$/, ".");
}

function lugar(f: Facto, t: TextosResumo["lugares"]): string {
  const modelo = f.tipo === "curva" ? t.curva
    : f.tipo === "reta" ? (f.curva === null ? t.retaMeta : t.reta)
    : f.curva === null ? t.daMeta : f.seguinte === null ? t.ateMeta : t.entre;
  return modelo.replace("{n}", f.nome).replace("{m}", String(f.seguinte));
}

/** O que as frases não dizem: a maior perda, quando nenhuma medida a mostra, e onde falta
 *  telemetria. Só com tudo medido se diz que não há nenhuma perda clara. */
export function fecho(todos: Facto[], ditos: Medido[], t: TextosResumo, sep: Sep): string | null {
  if (todos.length === 0) return null;
  const out: string[] = [];
  const pior = maior(todos.filter(perde));
  const semProva = pior?.provas.length === 0;
  if (semProva) out.push((pior.tipo === "entre" ? t.semCurvas : t.semProva).replace("{lugar}", lugar(pior, t.lugares)).replace("{s}", centesimas(pior.difMs, sep)));
  const semMedida = todos.filter((f) => f.difMs === null);
  if (semMedida.length) out.push(t.semMedida.replace("{lugares}", semMedida.map((f) => lugar(f, t.lugares)).join(", ")));
  if (!semProva && ditos.length === 0) {
    out.push(semMedida.length ? t.resto : t.semPerda);
    const melhor = todos.filter((f): f is Medido => f.difMs !== null && f.difMs <= -PERDA_MIN_MS)
      .reduce<Medido | null>((m, f) => (!m || f.difMs < m.difMs ? f : m), null);
    if (melhor) out.push(t.ganho.replace("{lugar}", lugar(melhor, t.lugares)).replace("{s}", centesimas(melhor.difMs, sep)));
  }
  return out.join(" ") || null;
}
