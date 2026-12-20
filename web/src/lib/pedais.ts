/** Pedais e volante pela telemetria do jogo (passo 3.14, PLANO §4.25): funciona com qualquer
 *  marca, porque só usa o que o jogo publica (acelerador e travão de 0 a 1, volante de −1 a 1).
 *
 *  Cinco verificações, sempre com o que se mediu (nada estimado):
 *  - travão a fundo: se nas travagens fortes chegas aos 100 %;
 *  - travar aos solavancos: o travão desce e volta a subir dentro da mesma travagem;
 *  - largar o travão cedo: depois de largar o travão, o carro rola sem pedais antes do ponto
 *    mais lento da curva;
 *  - acelerador a meio na reta: em reta e a direito, o acelerador fica entre 10 % e 90 %;
 *  - correções de volante: o volante muda de sentido várias vezes na mesma curva.
 *
 *  ⚠️ Os limites abaixo são provisórios (escolhidos pelo Claude, 20/12): afinar com as voltas
 *  de reconhecimento do Diogo e com pilotos reais. */
import { primeiroIndice, type Amostra } from "./volta-ficheiro.ts";

/** Travão a partir do qual se está a travar (o mesmo do engenheiro da app). */
const TRAVAO = 0.1;
/** "A fundo" no travão (o pedal raramente dá 255/255 certinho). */
const TRAVAO_FUNDO = 0.98;
/** Travagem forte: perde pelo menos isto de velocidade. */
const TRAVAGEM_FORTE_KMH = 60;
/** Uma travagem conta a partir deste comprimento (ignora toques). */
const TRAVAGEM_MIN_M = 10;
/** Solavanco: o travão desce isto e volta a subir isto dentro da mesma travagem. */
const SOLAVANCO = 0.15;
/** Rolar sem pedais antes do ponto mais lento a partir daqui (m). */
const ROLAR_M = 25;
const PEDAL_SOLTO = 0.1;
/** Reta: velocidade mínima, volante quase direito e um troço longo. */
const RETA_KMH = 150;
const RETA_VOLANTE = 0.05;
const ACEL_MEIO_MIN = 0.1;
const ACEL_MEIO_MAX = 0.9;
const ACEL_MEIO_M = 150;
/** Correção de volante: muda de sentido depois de andar isto. */
const CORRECAO = 0.05;
/** Curva com correções a mais a partir de tantas (uma curva limpa tem uma só mudança de
 *  sentido: virar e endireitar; as outras são correções). */
const CORRECOES_MAX = 2;

export type Travagem = { inicioM: number; fimM: number; maxTravao: number; perdaKmh: number; solavancos: number };

/** As travagens de uma volta: troços seguidos com travão ≥ 10 %, com pelo menos 10 m. */
export function travagens(s: Amostra[]): Travagem[] {
  const out: Travagem[] = [];
  let i = 0;
  while (i < s.length) {
    if (s[i].trav < TRAVAO) { i++; continue; }
    let j = i;
    while (j + 1 < s.length && s[j + 1].trav >= TRAVAO) j++;
    if (s[j].d - s[i].d >= TRAVAGEM_MIN_M) {
      const seg = s.slice(i, j + 1);
      out.push({
        inicioM: s[i].d,
        fimM: s[j].d,
        maxTravao: Math.max(...seg.map((x) => x.trav)),
        perdaKmh: s[i].kmh - Math.min(...seg.map((x) => x.kmh)),
        solavancos: solavancos(seg.map((x) => x.trav)),
      });
    }
    i = j + 1;
  }
  return out;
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

/** Metros a rolar sem pedais entre o fim da travagem e o ponto mais lento do troço [w0, w1]. */
export function rolarAntesDoApice(s: Amostra[], w0: number, w1: number): number | null {
  const lo = primeiroIndice(s, (x) => x.d >= w0);
  const hi = primeiroIndice(s, (x) => x.d > w1);
  if (hi - lo < 3) return null;
  let apice = lo;
  for (let i = lo; i < hi; i++) if (s[i].kmh < s[apice].kmh) apice = i;
  // Só se houve travagem antes do ápice dentro do troço (sem travar, não há "largar cedo").
  let ultimaTravagem = -1;
  for (let i = lo; i <= apice; i++) if (s[i].trav >= TRAVAO) ultimaTravagem = i;
  if (ultimaTravagem < 0) return null;
  let m = 0;
  for (let i = ultimaTravagem + 1; i <= apice; i++) {
    if (s[i].trav < PEDAL_SOLTO && s[i].acel < PEDAL_SOLTO) m += s[i].d - s[i - 1].d;
  }
  return Math.round(m);
}

/** Troços de reta com o acelerador a meio (m desde a meta), com pelo menos 150 m. */
export function acelMeioNaReta(s: Amostra[]): { inicioM: number; fimM: number }[] {
  const out: { inicioM: number; fimM: number }[] = [];
  let ini: number | null = null;
  const fecha = (fim: number) => {
    if (ini !== null && s[fim].d - s[ini].d >= ACEL_MEIO_M) out.push({ inicioM: Math.round(s[ini].d), fimM: Math.round(s[fim].d) });
    ini = null;
  };
  for (let i = 0; i < s.length; i++) {
    const x = s[i];
    const reta = x.kmh >= RETA_KMH && Math.abs(x.vol) < RETA_VOLANTE && x.trav < TRAVAO;
    const meio = x.acel > ACEL_MEIO_MIN && x.acel < ACEL_MEIO_MAX;
    if (reta && meio) {
      if (ini === null) ini = i;
    } else if (ini !== null) {
      fecha(i - 1);
    }
  }
  if (ini !== null) fecha(s.length - 1);
  return out;
}

/** Mudanças de sentido do volante em [w0, w1]: cada vez que volta para trás pelo menos 0,05
 *  desde o ponto mais longe a que tinha chegado nesse sentido. */
export function correcoesVolante(s: Amostra[], w0: number, w1: number): number {
  const lo = primeiroIndice(s, (x) => x.d >= w0);
  const hi = primeiroIndice(s, (x) => x.d > w1);
  if (hi <= lo) return 0;
  let n = 0;
  let sentido = 0;
  let extremo = s[lo].vol;
  for (let i = lo + 1; i < hi; i++) {
    const v = s[i].vol;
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
  return n;
}

export type Curva = { curva: number; w0: number; w1: number };

export type Estado = "bem" | "atencao" | "semDados";

export type AnalisePedais = {
  voltas: number;
  travaoFundo: { estado: Estado; fortes: number; aFundo: number; maxMediano: number | null };
  solavancos: { estado: Estado; travagens: number; comSolavancos: number; curvas: number[] };
  largarCedo: { estado: Estado; curvas: { curva: number; metros: number }[] };
  acelMeio: { estado: Estado; trocos: { inicioM: number; fimM: number }[] };
  volante: { estado: Estado; curvas: { curva: number; correcoes: number }[]; medidas: number };
};

/** Em que curva fica uma distância (a primeira cujo troço a contém). */
function curvaEm(curvas: Curva[], d: number): number | null {
  return curvas.find((c) => d >= c.w0 - 100 && d <= c.w1)?.curva ?? null;
}

const unicos = (v: number[]) => [...new Set(v)].sort((a, b) => a - b);

/** Analisa as voltas (amostras já lidas do ficheiro) com as curvas da sessão. */
export function analisarPedais(voltas: Amostra[][], curvas: Curva[]): AnalisePedais {
  const todas = voltas.flatMap((s) => travagens(s).map((t) => ({ t, s })));
  const fortes = todas.filter(({ t }) => t.perdaKmh >= TRAVAGEM_FORTE_KMH);
  const aFundo = fortes.filter(({ t }) => t.maxTravao >= TRAVAO_FUNDO).length;
  const maxes = fortes.map(({ t }) => t.maxTravao).sort((a, b) => a - b);
  const maxMediano = maxes.length ? maxes[Math.floor(maxes.length / 2)] : null;

  const comSol = todas.filter(({ t }) => t.solavancos > 0);
  const curvasSol = unicos(comSol.map(({ t }) => curvaEm(curvas, t.inicioM)).filter((c): c is number => c !== null));

  // Largar cedo e volante: por curva, o pior caso nas voltas (só o medido).
  const rolar = new Map<number, number>();
  const corr = new Map<number, number>();
  let medidasVolante = 0;
  for (const s of voltas) {
    for (const c of curvas) {
      const r = rolarAntesDoApice(s, c.w0, c.w1);
      if (r !== null && r >= ROLAR_M) rolar.set(c.curva, Math.max(rolar.get(c.curva) ?? 0, r));
      if (s.length && s[0].d <= c.w0 && s[s.length - 1].d >= c.w1) {
        medidasVolante++;
        const k = Math.max(0, correcoesVolante(s, c.w0, c.w1) - 1);
        if (k >= CORRECOES_MAX) corr.set(c.curva, Math.max(corr.get(c.curva) ?? 0, k));
      }
    }
  }
  const meio = voltas.flatMap((s) => acelMeioNaReta(s));
  const semVoltas = voltas.length === 0;
  return {
    voltas: voltas.length,
    travaoFundo: {
      estado: fortes.length === 0 ? "semDados" : aFundo === 0 ? "atencao" : "bem",
      fortes: fortes.length,
      aFundo,
      maxMediano: maxMediano === null ? null : Math.round(maxMediano * 100),
    },
    solavancos: {
      estado: todas.length === 0 ? "semDados" : comSol.length > 0 ? "atencao" : "bem",
      travagens: todas.length,
      comSolavancos: comSol.length,
      curvas: curvasSol,
    },
    largarCedo: {
      estado: semVoltas || curvas.length === 0 ? "semDados" : rolar.size > 0 ? "atencao" : "bem",
      curvas: [...rolar.entries()].map(([curva, metros]) => ({ curva, metros })).sort((a, b) => a.curva - b.curva),
    },
    acelMeio: {
      estado: semVoltas ? "semDados" : meio.length > 0 ? "atencao" : "bem",
      trocos: meio.slice(0, 10),
    },
    volante: {
      estado: medidasVolante === 0 ? "semDados" : corr.size > 0 ? "atencao" : "bem",
      curvas: [...corr.entries()].map(([curva, correcoes]) => ({ curva, correcoes })).sort((a, b) => a.curva - b.curva),
      medidas: medidasVolante,
    },
  };
}
