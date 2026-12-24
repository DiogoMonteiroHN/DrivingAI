/** "O que o engenheiro vê" (modo avançado): no máximo 3 frases, da maior perda para a menor,
 *  escolhidas por regras a partir do que se mediu nas duas voltas. Sem IA.
 *
 *  Uma frase só existe com perda clara (0,05 s ou mais no troço) e com prova medida. Diz o que é
 *  diferente e quanto custa; nunca diz a causa. Limites provisórios, a afinar com voltas reais. */
import { tempoNoTroco } from "./avancado.ts";
import { centesimas, type CurvaAvancada, type Frase } from "./avancado-grafico.ts";
import { segundosSemSinal, type Sep } from "./tempos.ts";
import { primeiroIndice, velocidadeEm, type Amostra } from "./volta-ficheiro.ts";

export const PERDA_MIN_MS = 50;
const MAX_FRASES = 3;
const MAX_PROVAS = 2;
/** A partir daqui a diferença conta como clara (o mesmo ponto de travagem do Duelo: 5 m). */
const LIMITE = { travagem: 5, vmin: 3, saida: 3, aceleracao: 10, entradaReta: 3, vmax: 3 };
/** Uma reta mais curta do que isto não diz nada por si. */
const RETA_MIN_M = 100;

/** Diferença medida (a escolhida menos a comparação): metros ou km/h. */
export type Prova = { tipo: keyof typeof LIMITE; valor: number };
export type Facto = {
  tipo: "curva" | "reta";
  /** A curva, ou a curva antes da reta (`null`: a reta da meta até à primeira curva). */
  curva: number | null;
  de: number;
  ate: number;
  difMs: number;
  provas: Prova[];
};

/** Travar mais cedo, levar menos velocidade e acelerar mais tarde: o lado que custa tempo. */
const custa = (p: Prova) => (p.tipo === "aceleracao" ? p.valor > 0 : p.valor < 0);
const ORDEM: Prova["tipo"][] = ["travagem", "vmin", "aceleracao", "saida", "entradaReta", "vmax"];

/** Metros entre as amostras à volta de um ponto: com o jogo a 20 pacotes por segundo são uns 4 m
 *  a 300 km/h, e uma diferença de travagem mais pequena do que isso não é medida, é ruído. */
function malha(s: Amostra[], d: number): number {
  const i = primeiroIndice(s, (x) => x.d >= d);
  return i > 0 && i < s.length ? s[i].d - s[i - 1].d : 0;
}

/** As provas que passam o limite, no máximo duas: a mais forte das que custam tempo e, depois
 *  dela, a mais forte das outras. Sem nenhuma que custe tempo, não há prova. */
function escolher(todas: { p: Prova; limite: number }[]): Prova[] {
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

export function factos(a: Amostra[], b: Amostra[], curvas: CurvaAvancada[], comprimentoM: number): Facto[] {
  const out: Facto[] = [];
  const prova = (tipo: Prova["tipo"], x: number | null | undefined, y: number | null | undefined, ruido = 0) =>
    x == null || y == null ? [] : [{ p: { tipo, valor: x - y }, limite: Math.max(LIMITE[tipo], ruido) }];
  for (const c of curvas) {
    if (c.difMs === null || c.difMs < PERDA_MIN_MS || !c.b) continue;
    const ruido = (x: number | null, y: number | null) => (x === null || y === null ? 0 : malha(a, x) + malha(b, y));
    const provas = escolher([
      ...prova("travagem", c.a.travagemM, c.b.travagemM, ruido(c.a.travagemM, c.b.travagemM)),
      ...prova("vmin", c.a.vminKmh, c.b.vminKmh),
      ...prova("saida", c.a.saidaKmh, c.b.saidaKmh),
      ...prova("aceleracao", c.a.aceleracaoM, c.b.aceleracaoM, ruido(c.a.aceleracaoM, c.b.aceleracaoM)),
    ]);
    if (provas.length) out.push({ tipo: "curva", curva: c.curva, de: c.w0, ate: c.w1, difMs: c.difMs, provas });
  }
  // As retas: do fim do troço de uma curva ao princípio do da seguinte.
  const limites = [null, ...curvas].map((c, i) => ({ antes: c, de: c ? c.w1 : 0, ate: i < curvas.length ? curvas[i].w0 : comprimentoM }));
  for (const r of limites) {
    // Na meta, da primeira à última amostra que as duas voltas têm.
    const de = Math.max(r.de, a[0]?.d ?? 0, b[0]?.d ?? 0);
    const ate = Math.min(r.ate, a[a.length - 1]?.d ?? 0, b[b.length - 1]?.d ?? 0);
    if (ate - de < RETA_MIN_M) continue;
    const [ta, tb] = [tempoNoTroco(a, de, ate), tempoNoTroco(b, de, ate)];
    if (ta === null || tb === null || ta - tb < PERDA_MIN_MS) continue;
    const km = (v: number | null) => (v === null ? null : Math.round(v));
    const maxima = (s: Amostra[]) => s.slice(primeiroIndice(s, (x) => x.d >= de), primeiroIndice(s, (x) => x.d > ate))
      .reduce<number | null>((m, x) => (m === null || x.kmh > m ? x.kmh : m), null);
    const provas = escolher([
      ...prova("entradaReta", km(velocidadeEm(a, de)), km(velocidadeEm(b, de))),
      ...prova("vmax", km(maxima(a)), km(maxima(b))),
    ]);
    if (provas.length) out.push({ tipo: "reta", curva: r.antes?.curva ?? null, de: Math.round(de), ate: Math.round(ate), difMs: ta - tb, provas });
  }
  return out.sort((x, y) => y.difMs - x.difMs).slice(0, MAX_FRASES);
}

export type TextosFrases = {
  curva: string; reta: string; retaMeta: string; e: string;
  travagem: { menos: string; mais: string }; vmin: { menos: string; mais: string }; saida: { menos: string; mais: string };
  aceleracao: { menos: string; mais: string }; entradaReta: { menos: string; mais: string }; vmax: { menos: string; mais: string };
};

/** Os factos em texto: "Curva 8: travas 14 m mais cedo e sais 9 km/h mais devagar. Custa 0,29 s." */
export function frases(lista: Facto[], t: TextosFrases, sep: Sep): Frase[] {
  return lista.map((f) => {
    const provas = f.provas.map((p) => t[p.tipo][p.valor < 0 ? "menos" : "mais"].replace("{x}", String(Math.abs(p.valor)))).join(t.e);
    const modelo = f.tipo === "curva" ? t.curva : f.curva === null ? t.retaMeta : t.reta;
    return {
      texto: modelo.replace("{n}", String(f.curva)).replace("{provas}", provas).replace("{s}", centesimas(f.difMs, sep)),
      de: f.de, ate: f.ate, curva: f.tipo === "curva" ? f.curva : null, ms: f.difMs,
    };
  });
}

export type TextosResumo = {
  mais: string; menos: string; igual: string; semPerda: string; ganho: string;
};

/** A frase de cima: quanto mais lenta ou mais rápida foi, pelos tempos oficiais. */
export function resumo(totalMs: number, a: string, b: string, t: TextosResumo, sep: Sep): string {
  const modelo = totalMs > 0 ? t.mais : totalMs < 0 ? t.menos : t.igual;
  const texto = modelo.replace("{a}", () => a).replace("{b}", () => b).replace("{s}", segundosSemSinal(totalMs, sep));
  return texto.charAt(0).toLocaleUpperCase() + texto.slice(1);
}

/** Sem frases: diz-se que não há perda clara e, se houver, onde se ganha mais. */
export function semFrases(curvas: CurvaAvancada[], t: TextosResumo, sep: Sep): string {
  const melhor = curvas.reduce<CurvaAvancada | null>(
    (m, c) => (c.difMs !== null && c.difMs <= -PERDA_MIN_MS && (!m || c.difMs < (m.difMs as number)) ? c : m), null);
  return melhor
    ? `${t.semPerda} ${t.ganho.replace("{n}", String(melhor.curva)).replace("{s}", centesimas(melhor.difMs as number, sep))}`
    : t.semPerda;
}
