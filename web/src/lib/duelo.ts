/** Duelo com um colega de equipa, curva a curva (PLANO §4.20): a minha volta e a dele, nas
 *  mesmas curvas (os mesmos troços para os dois), com o ponto de travagem, a velocidade no
 *  meio, o ponto de aceleração e o tempo ganho ou perdido em cada uma.
 *
 *  As medidas seguem as regras do engenheiro da app (`agent/crates/engineer/src/corners.rs`):
 *  travão a partir de 10 %, acelerador a fundo a partir de 90 %, curva = queda de 20 km/h. */
import { comTravagemHabitual, SALTO_M } from "./travagens.ts";
import { primeiroIndice, tempoEm, velocidadeEm, type Amostra } from "./volta-ficheiro.ts";

/** Conta como travar e como acelerador a fundo (também no modo avançado da sessão). */
export const TRAVAO = 0.1;
export const ACEL_FUNDO = 0.9;
/** Dois toques no travão até esta distância (m) um do outro, sem o carro ganhar mais do que esta
 *  velocidade (km/h) entre eles, são a mesma travagem (`SAME_BRAKING_*` na app). */
const MESMA_TRAVAGEM_M = 60;
const MESMA_TRAVAGEM_KMH = 1;
/** Uma curva é uma queda de velocidade destas. */
export const QUEDA_KMH = 20;
const MAX_CURVAS = 40;
/** O último troço acaba antes da meta: a volta em curso pode acabar uns metros antes. */
export const MARGEM_FIM_M = 30;
/** Abaixo disto (ms, para um lado ou outro) conta como igual. O mesmo da tabela curva a curva. */
export const IGUAL_MS = 20;

/** Uma curva a comparar: o número e o troço onde se mede o tempo (m desde a meta). */
export type Troco = { curva: number; w0: number; w1: number };

/** As medidas de uma curva numa volta (`corner_metrics`) de que se tira o troço. A velocidade mínima
 *  só serve para saber se a travagem está bem medida (`travagemDuvidosa`). */
export type MedidaTroco = { curva: number; travagem_m?: number | null; vmin_kmh?: number | null; aceleracao_m?: number | null };

/** O que se mede de um piloto numa curva. */
export type MedidaCurva = { travagemM: number; vminKmh: number; aceleracaoM: number; trocoMs: number };

export type CurvaDuelo = {
  curva: number;
  eu: MedidaCurva | null;
  colega: MedidaCurva | null;
  /** O meu tempo no troço menos o do colega (ms). Positivo = perco eu. */
  perdaMs: number | null;
};

/** Troços a partir das medidas por curva da minha volta (`corner_metrics`, com a numeração
 *  da sessão, a mesma do mapa): como na app, de 50 m antes da travagem a 100 m depois da
 *  aceleração, sem passar do fim da pista nem do meio do caminho até à curva vizinha (a app
 *  corta no meio entre ápices; aqui, sem o ápice, no meio entre os centros das curvas). Assim
 *  uma chicane não mistura as duas curvas nem conta o mesmo tempo duas vezes. */
export function trocosDasMedidas(medidas: MedidaTroco[], comprimentoM: number): Troco[] {
  const ok = medidas
    .filter((m) => Number.isInteger(m.curva) && m.curva >= 1 && m.curva <= 60)
    .filter((m) => m.travagem_m != null && m.aceleracao_m != null)
    .map((m) => ({ curva: m.curva, trav: m.travagem_m as number, acel: m.aceleracao_m as number }))
    .filter((m) => Number.isFinite(m.trav) && Number.isFinite(m.acel) && m.acel > m.trav)
    .sort((a, b) => a.trav - b.trav);
  const centro = (m: { trav: number; acel: number }) => (m.trav + m.acel) / 2;
  return ok
    .map((m, k) => {
      const antes = k > 0 ? (centro(ok[k - 1]) + centro(m)) / 2 : 0;
      const depois = k + 1 < ok.length ? (centro(m) + centro(ok[k + 1])) / 2 : comprimentoM;
      const w0 = Math.max(0, m.trav - 50, antes);
      const w1 = Math.min(m.acel + 100, comprimentoM - MARGEM_FIM_M, depois);
      return { curva: m.curva, w0, w1 };
    })
    .filter((t) => t.w1 > t.w0)
    .sort((a, b) => a.curva - b.curva)
    .slice(0, MAX_CURVAS);
}

/** Troços de uma volta com a numeração da sessão dela. A volta que foi a referência do engenheiro
 *  (muitas vezes a melhor: a primeira boa da sessão) não tem medidas, porque não havia com que a
 *  comparar. A numeração é fixa na sessão: servem as da volta da mesma sessão com mais curvas
 *  medidas (`outras`, por ordem de preferência). Vazio: nenhuma volta da sessão tem medidas.
 *  Uma travagem duvidosa face às outras voltas dá lugar à habitual: com ela, o troço da curva
 *  começava já depois da travagem. */
export function trocosDaSessao(proprias: MedidaTroco[], outras: MedidaTroco[][], comprimentoM: number): Troco[] {
  const meus = trocosDasMedidas(comTravagemHabitual(proprias, outras), comprimentoM);
  if (meus.length > 0) return meus;
  return outras.map((m) => trocosDasMedidas(comTravagemHabitual(m, outras.filter((o) => o !== m)), comprimentoM)).reduce<Troco[]>((a, b) => (b.length > a.length ? b : a), []);
}

/** Troços encontrados na própria volta (quando não há medidas por curva): o mesmo método da
 *  app (`detect_corners`). Numeração 1, 2, 3… pela ordem na volta. */
export function trocosDetetados(s: Amostra[], comprimentoM: number): Troco[] {
  const apices: number[] = [];
  let pico = -Infinity;
  let vale: number | null = null;
  for (let i = 0; i < s.length; i++) {
    const v = s[i].kmh;
    if (!Number.isFinite(v)) continue;
    if (vale === null) {
      if (v > pico) pico = v;
      else if (v < pico - QUEDA_KMH) vale = i;
    } else if (v < s[vale].kmh) {
      vale = i;
    } else if (v > s[vale].kmh + QUEDA_KMH) {
      apices.push(vale);
      vale = null;
      pico = v;
      if (apices.length >= MAX_CURVAS) break;
    }
  }
  if (vale !== null && apices.length < MAX_CURVAS) apices.push(vale);
  const out: Troco[] = [];
  apices.forEach((a, k) => {
    const lo = k === 0 ? 0 : (apices[k - 1] + a) >> 1;
    const hi = k + 1 < apices.length ? (a + apices[k + 1]) >> 1 : s.length - 1;
    const m = medir(s.slice(lo, hi + 1), a - lo);
    const w0 = Math.max(m.travagemM - 50, s[lo].d);
    const w1 = Math.min(m.aceleracaoM + 100, s[hi].d, comprimentoM - MARGEM_FIM_M);
    out.push({ curva: k + 1, w0, w1: Math.max(w1, w0) });
  });
  return out.filter((t) => t.w1 > t.w0);
}

/** Mede uma curva a partir do índice do ponto mais lento (como `measure` na app 0.2.2: quem larga o
 *  travão um instante e volta a travar começou no primeiro toque). */
export function medir(seg: Amostra[], apice: number): { travagemM: number; vminKmh: number; aceleracaoM: number } {
  let trav = apice;
  const travou = seg.slice(0, apice + 1).some((x) => x.trav >= TRAVAO);
  for (;;) {
    while (trav > 0) {
      const p = seg[trav - 1];
      const ainda = travou ? p.trav >= TRAVAO || seg[trav].trav < TRAVAO : p.acel < ACEL_FUNDO;
      if (!ainda) break;
      trav--;
    }
    const antes = travou ? toqueAntes(seg, trav) : null;
    if (antes === null) break;
    trav = antes;
  }
  const acel = seg.slice(apice).find((x) => x.acel >= ACEL_FUNDO) ?? seg[seg.length - 1];
  return { travagemM: seg[trav].d, vminKmh: seg[apice].kmh, aceleracaoM: acel.d };
}

/** O fim do toque no travão antes do que começa em `i`, se for a mesma travagem (como `earlier_tap`
 *  na app); senão `null`. */
function toqueAntes(seg: Amostra[], i: number): number | null {
  for (let k = i - 1; k >= 0; k--) {
    if (!(seg[i].d - seg[k].d <= MESMA_TRAVAGEM_M && seg[k].kmh >= seg[i].kmh - MESMA_TRAVAGEM_KMH)) return null;
    if (seg[k].trav >= TRAVAO) return k;
  }
  return null;
}

/** Mede um piloto num troço (como `lap_metrics` na app): só se a volta cobrir o troço inteiro
 *  (desde 100 m antes), se a travagem começar dentro dele e se houver acelerador a fundo antes
 *  do fim. Senão `null`: nada estimado. */
export function medirNoTroco(s: Amostra[], t: Troco): MedidaCurva | null {
  if (s.length === 0 || s[0].d > t.w0 - 100 || s[s.length - 1].d < t.w1) return null;
  const lo = primeiroIndice(s, (x) => x.d >= t.w0 - 100);
  const hi = primeiroIndice(s, (x) => x.d > t.w1);
  if (hi <= lo) return null;
  const seg = s.slice(lo, hi);
  let apice = -1;
  for (let i = 0; i < seg.length; i++) {
    if (seg[i].d < t.w0 || !Number.isFinite(seg[i].kmh)) continue;
    if (apice < 0 || seg[i].kmh < seg[apice].kmh) apice = i;
  }
  if (apice < 0) return null;
  const m = medir(seg, apice);
  if (m.travagemM <= seg[0].d + 0.5 || m.aceleracaoM >= seg[seg.length - 1].d - 0.5) return null;
  const a = tempoEm(s, t.w0);
  const b = tempoEm(s, t.w1);
  if (a === null || b === null) return null;
  const trocoMs = b - a;
  if (!(Number.isFinite(trocoMs) && trocoMs > 0 && trocoMs <= 60_000)) return null;
  return { ...m, trocoMs };
}

/** As duas voltas, curva a curva, nos mesmos troços. */
export function compararCurvas(eu: Amostra[], colega: Amostra[], trocos: Troco[]): CurvaDuelo[] {
  return trocos.map((t) => {
    const a = medirNoTroco(eu, t);
    const b = medirNoTroco(colega, t);
    return { curva: t.curva, eu: a, colega: b, perdaMs: a && b ? Math.round(a.trocoMs - b.trocoMs) : null };
  });
}

/** Onde mais perco: a curva com mais tempo perdido (acima do "igual"). */
export function ondeMaisPerco(curvas: CurvaDuelo[]): CurvaDuelo | null {
  let pior: CurvaDuelo | null = null;
  for (const c of curvas) {
    if (c.perdaMs === null || c.perdaMs < IGUAL_MS) continue;
    if (!pior || c.perdaMs > (pior.perdaMs as number)) pior = c;
  }
  return pior;
}

/** Os dois traços de velocidade, um ponto a cada `passoM` metros, para o gráfico. Só onde as
 *  duas voltas têm dados (nada inventado nos buracos). */
export function tracos(eu: Amostra[], colega: Amostra[], comprimentoM: number, passoM = 10) {
  const pontos: { d: number; eu: number; colega: number }[] = [];
  for (let d = 0; d <= comprimentoM; d += passoM) {
    const a = velocidadeEm(eu, d);
    const b = velocidadeEm(colega, d);
    if (a === null || b === null) continue;
    pontos.push({ d, eu: Math.round(a * 10) / 10, colega: Math.round(b * 10) / 10 });
  }
  return pontos;
}

/** Caminho SVG de um traço (x = distância, y = velocidade), já à escala do gráfico. */
export function caminho(
  pontos: { d: number; v: number }[],
  escala: { largura: number; altura: number; maxD: number; maxV: number },
): string {
  const { largura, altura, maxD, maxV } = escala;
  if (pontos.length === 0 || maxD <= 0 || maxV <= 0) return "";
  let s = "";
  let anterior: number | null = null;
  for (const p of pontos) {
    const x = Math.round((p.d / maxD) * largura * 10) / 10;
    const y = Math.round((altura - (p.v / maxV) * altura) * 10) / 10;
    // Um buraco de mais de 50 m nos dados corta a linha (não se liga o que não se mediu).
    s += anterior !== null && p.d - anterior <= 50 ? `L${x},${y}` : `M${x},${y}`;
    anterior = p.d;
  }
  return s;
}

/** Diferença no ponto de travagem: positivo = o colega trava mais tarde (m). `null` também com
 *  100 m ou mais: aí não travaram para o mesmo sítio (numa chicane, um pode travar duas vezes). */
export function travaMaisTarde(c: CurvaDuelo): number | null {
  const m = c.eu && c.colega ? Math.round(c.colega.travagemM - c.eu.travagemM) : null;
  return m !== null && Math.abs(m) < SALTO_M ? m : null;
}

/** Diferença na velocidade mínima: positivo = o colega leva mais velocidade (km/h). */
export function maisVelocidade(c: CurvaDuelo): number | null {
  return c.eu && c.colega ? Math.round(c.colega.vminKmh - c.eu.vminKmh) : null;
}
