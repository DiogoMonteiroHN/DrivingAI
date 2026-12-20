/** Pedais e volante pela telemetria do jogo (passo 3.14, PLANO §4.25): funciona com qualquer
 *  marca, porque só usa o que o jogo publica (acelerador e travão de 0 a 1, volante de −1 a 1).
 *
 *  Cinco verificações, sempre com o que se mediu (nada estimado):
 *  - travão a fundo: se nas travagens fortes chegas aos 100 %;
 *  - travar aos solavancos: o travão desce e volta a subir enquanto o carro ainda abranda;
 *  - largar o travão cedo: depois de largar o travão, o carro rola sem pedais antes do ponto
 *    mais lento da curva;
 *  - acelerador a meio na reta: em reta e a direito, o acelerador fica entre 10 % e 90 %;
 *  - correções de volante: o volante vai e volta no mesmo sentido, entre virar e acelerar.
 *
 *  Uma coisa só fica "a rever" quando acontece na maioria das voltas analisadas (uma volta com
 *  tráfego ou um erro isolado não chega). ⚠️ Limites provisórios (escolhidos pelo Claude,
 *  20/12): afinar com as voltas de reconhecimento do Diogo e com pilotos reais. */
import { primeiroIndice, type Amostra } from "./volta-ficheiro.ts";

/** Travão a partir do qual se está a travar (o mesmo do engenheiro da app). */
const TRAVAO = 0.1;
/** "A fundo" no travão (o pedal raramente dá 255/255 certinho). */
const TRAVAO_FUNDO = 0.98;
/** Travagem forte: perde pelo menos isto de velocidade. */
const TRAVAGEM_FORTE_KMH = 60;
/** Uma travagem conta a partir deste comprimento (ignora toques). */
const TRAVAGEM_MIN_M = 10;
/** Duas travagens a menos disto, sem acelerador pelo meio, são a mesma (largou e voltou). */
const JUNTAR_M = 40;
/** Solavanco: o travão desce isto e volta a subir isto, antes do ponto mais lento. */
const SOLAVANCO = 0.15;
/** Rolar sem pedais antes do ponto mais lento a partir daqui (ms). */
export const ROLAR_MS = 600;
const PEDAL_SOLTO = 0.1;
/** Reta: velocidade mínima, volante quase direito e um troço longo. */
const RETA_KMH = 150;
const RETA_VOLANTE = 0.05;
const RETA_MIN_M = 150;
const ACEL_MEIO_MIN = 0.1;
const ACEL_MEIO_MAX = 0.9;
/** Correção de volante: volta para trás isto sem mudar de lado. */
const CORRECAO = 0.05;
const VIRAR = 0.1;
/** Curva com correções a mais a partir de tantas. */
export const CORRECOES_MAX = 2;

export type Travagem = { inicioM: number; fimM: number; maxTravao: number; perdaKmh: number; solavancos: number };

/** As travagens de uma volta: troços com travão ≥ 10 % com pelo menos 10 m. Se o piloto
 *  larga o travão e volta a travar logo a seguir sem acelerar, é a mesma travagem (e conta
 *  como solavanco). */
export function travagens(s: Amostra[]): Travagem[] {
  const zonas: [number, number][] = [];
  let i = 0;
  while (i < s.length) {
    if (s[i].trav < TRAVAO) { i++; continue; }
    let j = i;
    while (j + 1 < s.length && s[j + 1].trav >= TRAVAO) j++;
    const ant = zonas[zonas.length - 1];
    const semAcel = ant !== undefined && s.slice(ant[1] + 1, i).every((x) => x.acel < PEDAL_SOLTO);
    if (ant && s[i].d - s[ant[1]].d < JUNTAR_M && semAcel) ant[1] = j;
    else zonas.push([i, j]);
    i = j + 1;
  }
  return zonas
    .filter(([a, b]) => s[b].d - s[a].d >= TRAVAGEM_MIN_M)
    .map(([a, b]) => {
      const seg = s.slice(a, b + 1);
      let min = 0;
      for (let k = 1; k < seg.length; k++) if (seg[k].kmh < seg[min].kmh) min = k;
      return {
        inicioM: s[a].d,
        fimM: s[b].d,
        maxTravao: Math.max(...seg.map((x) => x.trav)),
        perdaKmh: s[a].kmh - seg[min].kmh,
        // Só até ao ponto mais lento: depois disso, voltar a travar é outra curva (chicane).
        solavancos: solavancos(seg.slice(0, min + 1).map((x) => x.trav)),
      };
    });
}

/** Quantas vezes o travão desce pelo menos 15 pontos e volta a subir 15 pontos. */
export function solavancos(v: number[]): number {
  let n = 0;
  let pico = v[0] ?? 0;
  let vale: number | null = null;
  for (const x of v) {
    if (vale === null) {
      if (x > pico) pico = x;
      else if (pico - x >= SOLAVANCO) vale = x;
    } else if (x < vale) {
      vale = x;
    } else if (x - vale >= SOLAVANCO) {
      n++;
      pico = x;
      vale = null;
    }
  }
  return n;
}

/** Tempo (ms) a rolar sem pedais entre o fim da travagem e o ponto mais lento do troço.
 *  `null` se não houve travagem no troço (aí não há "largar cedo"). */
export function rolarAntesDoApice(s: Amostra[], w0: number, w1: number): number | null {
  const lo = primeiroIndice(s, (x) => x.d >= w0);
  const hi = primeiroIndice(s, (x) => x.d > w1);
  if (hi - lo < 3) return null;
  let apice = lo;
  for (let i = lo; i < hi; i++) if (s[i].kmh < s[apice].kmh) apice = i;
  let ultimaTravagem = -1;
  for (let i = lo; i <= apice; i++) if (s[i].trav >= TRAVAO) ultimaTravagem = i;
  if (ultimaTravagem < 0) return null;
  let ms = 0;
  for (let i = ultimaTravagem + 1; i <= apice; i++) {
    if (s[i].trav < PEDAL_SOLTO && s[i].acel < PEDAL_SOLTO) ms += s[i].t - s[i - 1].t;
  }
  return Math.round(ms);
}

export type Reta = { inicioM: number; fimM: number; meio: boolean };

/** Retas de uma volta (≥ 150 km/h, volante direito, sem travão, ≥ 150 m) e se o acelerador
 *  ficou a meio (entre 10 % e 90 %) em 150 m seguidos ou mais. */
export function retas(s: Amostra[]): Reta[] {
  const out: Reta[] = [];
  let ini: number | null = null;
  let meioIni: number | null = null;
  let meio = false;
  const fecha = (fim: number) => {
    if (ini !== null && s[fim].d - s[ini].d >= RETA_MIN_M) {
      out.push({ inicioM: Math.round(s[ini].d), fimM: Math.round(s[fim].d), meio });
    }
    ini = null;
    meioIni = null;
    meio = false;
  };
  for (let i = 0; i < s.length; i++) {
    const x = s[i];
    const reta = x.kmh >= RETA_KMH && Math.abs(x.vol) < RETA_VOLANTE && x.trav < TRAVAO;
    if (!reta) {
      if (ini !== null) fecha(i - 1);
      continue;
    }
    if (ini === null) ini = i;
    if (x.acel > ACEL_MEIO_MIN && x.acel < ACEL_MEIO_MAX) {
      if (meioIni === null) meioIni = i;
      if (x.d - s[meioIni].d >= RETA_MIN_M) meio = true;
    } else {
      meioIni = null;
    }
  }
  if (ini !== null) fecha(s.length - 1);
  return out;
}

/** Correções de volante em [w0, w1], entre virar (volante ≥ 10 %) e o acelerador a fundo:
 *  vezes que o volante volta para trás 5 pontos e depois vai outra vez, sem mudar de lado
 *  (mudar de lado é uma chicane, não uma correção). `null` se não se mediu. */
export function correcoesVolante(s: Amostra[], w0: number, w1: number): number | null {
  const lo = primeiroIndice(s, (x) => x.d >= w0);
  const hi = primeiroIndice(s, (x) => x.d > w1);
  if (hi - lo < 3) return null;
  let apice = lo;
  for (let i = lo; i < hi; i++) if (s[i].kmh < s[apice].kmh) apice = i;
  let a = -1;
  for (let i = lo; i <= apice; i++) if (Math.abs(s[i].vol) >= VIRAR) { a = i; break; }
  if (a < 0) return null;
  let b = -1;
  for (let i = apice; i < hi; i++) if (s[i].acel >= 0.9) { b = i; break; }
  if (b < 0) return null;
  let n = 0;
  let sentido = 0;
  let extremo = s[a].vol;
  for (let i = a + 1; i <= b; i++) {
    const v = s[i].vol;
    if (Math.sign(v) !== Math.sign(extremo) || Math.abs(v) < VIRAR) {
      // Mudou de lado ou endireitou: recomeça (não é correção).
      sentido = 0;
      extremo = v;
      continue;
    }
    if (sentido === 0) {
      if (Math.abs(v - extremo) >= CORRECAO) { sentido = Math.sign(v - extremo); extremo = v; }
    } else if ((v - extremo) * sentido > 0) {
      extremo = v;
    } else if (Math.abs(v - extremo) >= CORRECAO) {
      n++;
      sentido = -sentido;
      extremo = v;
    }
  }
  // Uma volta para trás é o normal (vira mais e depois abre). As outras são correções.
  return Math.max(0, n - 1);
}

export type Curva = { curva: number; w0: number; w1: number };

/** "bem", "atencao" (na maioria das voltas), "info" (só um número, sem juízo) ou sem dados. */
export type Estado = "bem" | "atencao" | "info" | "semDados";

export type AnalisePedais = {
  voltas: number;
  travaoFundo: { estado: Estado; fortes: number; aFundo: number; maxMediano: number | null };
  solavancos: { estado: Estado; travagens: number; voltasCom: number; curvas: number[] };
  largarCedo: { estado: Estado; medidas: number; curvas: { curva: number; ms: number }[] };
  acelMeio: { estado: Estado; chuva: boolean; trocos: { inicioM: number; fimM: number }[] };
  volante: { estado: Estado; medidas: number; curvas: { curva: number; correcoes: number }[] };
};

function curvaEm(curvas: Curva[], d: number): number | null {
  return curvas.find((c) => d >= c.w0 && d <= c.w1)?.curva ?? null;
}

const mediana = (v: number[]) => [...v].sort((a, b) => a - b)[v.length >> 1];

/** Maioria (mais de metade) das vezes medidas; com uma só, essa. */
const maioria = (n: number, total: number) => total > 0 && n * 2 > total;

/** Analisa as voltas (amostras já lidas do ficheiro) com as curvas da sessão. `chuva`: a
 *  verificação do acelerador na reta não se faz (à chuva, acelerar a meio é normal). */
export function analisarPedais(voltas: Amostra[][], curvas: Curva[], chuva = false): AnalisePedais {
  const total = voltas.length;
  const porVolta = voltas.map((s) => travagens(s));
  const todas = porVolta.flat();
  const fortes = todas.filter((t) => t.perdaKmh >= TRAVAGEM_FORTE_KMH);
  const aFundo = fortes.filter((t) => t.maxTravao >= TRAVAO_FUNDO).length;
  const maxMediano = fortes.length ? Math.round(mediana(fortes.map((t) => t.maxTravao)) * 100) : null;

  const voltasComSol = porVolta.filter((ts) => ts.some((t) => t.solavancos > 0)).length;
  const curvasSol = [...new Set(todas.filter((t) => t.solavancos > 0)
    .map((t) => curvaEm(curvas, t.inicioM)).filter((c): c is number => c !== null))].sort((a, b) => a - b);

  // Por curva: em quantas voltas se mediu, em quantas aconteceu, e o valor típico.
  const rolar = new Map<number, number[]>();
  const corr = new Map<number, number[]>();
  const medidasPorCurva = new Map<number, { rolar: number; volante: number }>();
  let medidasRolar = 0;
  let medidasVolante = 0;
  for (const s of voltas) {
    for (const c of curvas) {
      const m = medidasPorCurva.get(c.curva) ?? { rolar: 0, volante: 0 };
      const r = rolarAntesDoApice(s, c.w0, c.w1);
      if (r !== null) {
        medidasRolar++;
        m.rolar++;
        if (r >= ROLAR_MS) rolar.set(c.curva, [...(rolar.get(c.curva) ?? []), r]);
      }
      const k = correcoesVolante(s, c.w0, c.w1);
      if (k !== null) {
        medidasVolante++;
        m.volante++;
        if (k >= CORRECOES_MAX) corr.set(c.curva, [...(corr.get(c.curva) ?? []), k]);
      }
      medidasPorCurva.set(c.curva, m);
    }
  }
  const rolarMaioria = [...rolar.entries()]
    .filter(([c, v]) => maioria(v.length, medidasPorCurva.get(c)?.rolar ?? 0))
    .map(([curva, v]) => ({ curva, ms: mediana(v) }))
    .sort((a, b) => a.curva - b.curva);
  const corrMaioria = [...corr.entries()]
    .filter(([c, v]) => maioria(v.length, medidasPorCurva.get(c)?.volante ?? 0))
    .map(([curva, v]) => ({ curva, correcoes: mediana(v) }))
    .sort((a, b) => a.curva - b.curva);

  // Retas: as mesmas retas das várias voltas juntam-se (sobrepostas); conta-se em quantas
  // voltas o acelerador ficou a meio.
  const grupos: { inicioM: number; fimM: number; voltas: Set<number>; meio: Set<number> }[] = [];
  voltas.forEach((s, iv) => {
    for (const r of retas(s)) {
      const g = grupos.find((x) => r.inicioM < x.fimM && r.fimM > x.inicioM);
      if (g) {
        g.inicioM = Math.min(g.inicioM, r.inicioM);
        g.fimM = Math.max(g.fimM, r.fimM);
        g.voltas.add(iv);
        if (r.meio) g.meio.add(iv);
      } else {
        grupos.push({ inicioM: r.inicioM, fimM: r.fimM, voltas: new Set([iv]), meio: new Set(r.meio ? [iv] : []) });
      }
    }
  });
  const meio = grupos.filter((g) => maioria(g.meio.size, g.voltas.size))
    .map((g) => ({ inicioM: g.inicioM, fimM: g.fimM }))
    .sort((a, b) => a.inicioM - b.inicioM);

  return {
    voltas: total,
    travaoFundo: {
      estado: fortes.length === 0 ? "semDados"
        : maioria(aFundo, fortes.length) ? "bem"
        : aFundo === 0 && fortes.length >= 3 ? "atencao"
        : "info",
      fortes: fortes.length,
      aFundo,
      maxMediano,
    },
    solavancos: {
      estado: todas.length === 0 ? "semDados" : maioria(voltasComSol, total) ? "atencao" : "bem",
      travagens: todas.length,
      voltasCom: voltasComSol,
      curvas: curvasSol,
    },
    largarCedo: {
      estado: medidasRolar === 0 ? "semDados" : rolarMaioria.length > 0 ? "atencao" : "bem",
      medidas: medidasRolar,
      curvas: rolarMaioria,
    },
    acelMeio: {
      estado: chuva || grupos.length === 0 ? "semDados" : meio.length > 0 ? "atencao" : "bem",
      chuva,
      trocos: meio.slice(0, 10),
    },
    volante: {
      estado: medidasVolante === 0 ? "semDados" : corrMaioria.length > 0 ? "atencao" : "bem",
      medidas: medidasVolante,
      curvas: corrMaioria,
    },
  };
}
