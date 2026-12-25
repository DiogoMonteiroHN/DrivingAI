/** Pontos de travagem mal medidos. Numa chicane com duas travagens, a app pode medir a segunda
 *  numa volta e a primeira em todas as outras: essa volta parece travar muito mais tarde. É aqui que
 *  se decide o que não se dá como certo, para todos os sítios do site que comparam travagens: o
 *  mapa, os factos da equipa, o debrief, o Duelo e os troços onde se medem as curvas (também nos
 *  pedais, no modo avançado e no estilo).
 *  Funções puras, sem mais nada do site atrás (também vão para o browser). */

/** A partir daqui (m), a diferença já não é o piloto: é má medida ou outra maneira de fazer a
 *  curva. É o limite dos conselhos da app (`MAX_GAP_ADVICE_M` em `corners.rs`). */
export const SALTO_M = 100;

/** O que se lê de `corner_metrics`; o que faltar conta como não medido. */
export type MedidaTravagem = { curva: number; travagem_m?: number | null; vmin_kmh?: number | null; aceleracao_m?: number | null };

const numero = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x);

export function mediana(xs: number[]): number | null {
  if (xs.length === 0) return null;
  const s = [...xs].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 ? s[m] : Math.round((s[m - 1] + s[m]) / 2);
}

/** Uma travagem é duvidosa se estiver a 100 m ou mais das outras voltas nessa curva (ou 6 vezes o
 *  desvio mediano, se o piloto variar muito) e o resto da curva for igual: quem trava mesmo 100 m
 *  mais tarde não chega à mesma velocidade mínima nem ao fundo no mesmo sítio. Não prova que a
 *  medida está errada; só não se dá como certa. Com menos de três outras voltas não há com que
 *  comparar, e fica como está. */
export function travagemDuvidosa(m: Omit<MedidaTravagem, "curva">, outras: Omit<MedidaTravagem, "curva">[]): boolean {
  const longe = (campo: "travagem_m" | "vmin_kmh" | "aceleracao_m", limite: number): boolean | null => {
    const xs = outras.map((o) => o[campo]).filter(numero);
    const x = m[campo];
    if (!numero(x) || xs.length < 3) return null;
    const meio = mediana(xs)!;
    const salto = Math.abs(x - meio);
    // Só na travagem é que o próprio limite já conta (100 m ou mais).
    return salto > 6 * mediana(xs.map((o) => Math.abs(o - meio)))! && (campo === "travagem_m" ? salto >= limite : salto > limite);
  };
  return longe("travagem_m", SALTO_M) === true && longe("vmin_kmh", 10) !== true && longe("aceleracao_m", 30) !== true;
}

const daCurva = <M extends MedidaTravagem>(voltas: M[][], curva: number) => voltas.flatMap((v) => v.filter((m) => m.curva === curva));

/** As medidas de uma volta com as travagens que se podem mostrar e os números das curvas onde ela
 *  é duvidosa face às outras voltas da sessão. */
export function separarTravagens<M extends MedidaTravagem>(volta: M[], outras: M[][]): { certas: M[]; duvidosas: number[] } {
  const duvidosas = volta.filter((m) => travagemDuvidosa(m, daCurva(outras, m.curva))).map((m) => m.curva).sort((a, b) => a - b);
  return { certas: volta.filter((m) => !duvidosas.includes(m.curva)), duvidosas };
}

/** As medidas de uma volta para saber onde fica cada curva na pista (nunca para dizer onde o piloto
 *  travou): uma travagem duvidosa dá lugar à habitual das outras voltas. Senão, o troço da curva
 *  começava já depois da travagem. */
export function comTravagemHabitual<M extends MedidaTravagem>(volta: M[], outras: M[][]): M[] {
  return volta.map((m) => {
    const delas = daCurva(outras, m.curva);
    return travagemDuvidosa(m, delas) ? { ...m, travagem_m: mediana(delas.map((o) => o.travagem_m).filter(numero)) } : m;
  });
}

/** As medidas da mesma curva, em várias voltas, sem as que travam a `salto` metros ou mais do sítio
 *  do costume: para saber quanto o piloto varia, um salto desses não conta, faça o que fizer o resto
 *  da curva. O costume é a travagem do meio, uma que se mediu mesmo: com metade das voltas em cada
 *  travagem de uma chicane, a média das duas não era sítio nenhum. */
export function semSaltos<M extends Omit<MedidaTravagem, "curva">>(medidas: M[], salto: number): M[] {
  const xs = medidas.map((m) => m.travagem_m).filter(numero).sort((a, b) => a - b);
  const meio = xs[(xs.length - 1) >> 1];
  return medidas.filter((m) => !numero(m.travagem_m) || Math.abs(m.travagem_m - meio) < salto);
}
