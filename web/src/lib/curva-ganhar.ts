/** O que o piloto faz de diferente quando passa mais depressa numa curva: as passagens mais rápidas dele
 *  contra as outras dele. É o que anda junto, não a causa. A mesma conta para a conversa por voz
 *  (chamada-valores) e para o debrief escrito (prioridades). Funções puras (node --test). */
import type { MedidaCurva, VoltaDebrief } from "./debrief.ts";
import { mediana, travagemDuvidosa } from "./travagens.ts";

/** Menos do que isto não se distingue de uma volta para a outra. */
export const MIN_FUNDO_M = 5;
export const MIN_VMIN_KMH = 2;
/** Mais do que isto, a travagem não é outra maneira de fazer a curva: é outra medida (numa chicane,
 *  a app junta dois toques no travão até 60 m um do outro). */
const MAX_TRAVAGEM_M = 60;
/** Passagens por uma curva em cada grupo, e quanto têm de diferir em tempo, para as comparar. */
const MIN_PASSAGENS = 3;
const MIN_ENTRE_GRUPOS_MS = 30;
/** Mais lenta do que isto face à melhor (107 %, como na consistência do estilo), uma volta tem
 *  trânsito, boxes ou um Safety Car: não mostra como o piloto conduz. */
const RITMO_LIMPO = 1.07;
/** Com menos de 20 ms a página já mostra a curva como "igual" (tabela curva a curva). */
export const MIN_PERDA_MS = 20;

const numero = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x);
const numeros = (xs: (number | null | undefined)[]) => xs.filter(numero);
type Medida = { curva: number; delta_ms: number | null };
type Passagem<M extends Medida> = M & { delta_ms: number };
/** Uma volta com o que estas contas usam dela. */
type Volta<M extends Medida> = { numero: number; tempo_ms: number | null; valida: boolean; corner_metrics?: M[] | null };
export const comDelta = <M extends Medida>(m: M): m is Passagem<M> => numero(m.delta_ms);
const juntarPorCurva = <M extends Medida>(ps: Passagem<M>[]) => {
  const curvas = new Map<number, Passagem<M>[]>();
  for (const p of ps) curvas.set(p.curva, [...(curvas.get(p.curva) ?? []), p]);
  return curvas;
};
export type ComTempo = VoltaDebrief & { tempo_ms: number };
export const comTempo = <V extends { tempo_ms: number | null }>(v: V): v is V & { tempo_ms: number } => numero(v.tempo_ms) && v.tempo_ms > 0;
/** A melhor volta que contou. Empate: a primeira a fazer o tempo, como na página. */
export const voltaMaisRapida = <V extends { tempo_ms: number | null; valida: boolean }>(voltas: V[]) =>
  voltas.filter((v) => v.valida).filter(comTempo).reduce<(V & { tempo_ms: number }) | null>((a, v) => (a && a.tempo_ms <= v.tempo_ms ? a : v), null);

/** Até este tempo, uma volta é a ritmo normal. */
export const limiteDeRitmo = (voltas: { tempo_ms: number | null; valida: boolean }[]) => (voltaMaisRapida(voltas)?.tempo_ms ?? Infinity) * RITMO_LIMPO;

/** Quanto o piloto costuma perder numa curva (mediana, + = perdido) e em quantas voltas se mediu, das `de` que
 *  entram nessa conta. `ateAli`: não se sabe contra a melhor volta da sessão, só contra a melhor até cada uma. */
export type CurvaMedida = { curva: number; ms: number; n: number; de: number; ateAli: boolean };
/** Dá para dizer "costumas": três voltas ou mais, e pelo menos metade das que se podiam medir. Uma curva que se faz
 *  a fundo só fica medida quando o piloto levanta o pé: o que perde aí não é o costume. */
export const eCostume = (c: CurvaMedida) => c.n >= MIN_PASSAGENS && c.n * 2 >= c.de;

/** Curva a curva, quanto costuma custar ao piloto: as voltas limpas contra a melhor volta dele. A perda que a
 *  app mede é contra a melhor até ali, que vai mudando: quem melhorou uma curva a meio da corrida tinha nela uma
 *  mediana perto de zero, e a que mais custa ficava escondida. Onde não se sabe quanto a melhor volta fez nessa
 *  curva, ou há poucas voltas assim, fica a perda que a app mediu em cada volta válida a ritmo normal: nas de
 *  arrefecer os pneus ou carregar a bateria, segundos por curva não são tempo perdido.
 *  `voltas` por ordem; é a única conta destas: o cartão, o debrief escrito e a conversa usam-na todos. */
export function curvasMedidas<M extends Medida>(voltas: Volta<M>[], limpas: Volta<M>[], parou: (n: number) => boolean): CurvaMedida[] {
  const comparaveis = passagensComparaveis(voltas, parou);
  const melhor = voltaMaisRapida(voltas)?.numero;
  const naMelhor = new Map((melhor === undefined ? [] : comparaveis.get(melhor) ?? []).map((m) => [m.curva, m.delta_ms]));
  const limite = limiteDeRitmo(voltas);
  const comMedidas = (vs: Passagem<M>[][]) => vs.filter((ms) => ms.length > 0);
  const dasLimpas = comMedidas(limpas.filter((v) => v.numero !== melhor).map((v) => comparaveis.get(v.numero) ?? []));
  const dasValidas = comMedidas(voltas.filter((v) => v.valida && !(comTempo(v) && v.tempo_ms > limite)).map((v) => (v.corner_metrics ?? []).filter(comDelta)));
  const [contraMelhor, cruas] = [juntarPorCurva(dasLimpas.flat()), juntarPorCurva(dasValidas.flat())];
  return [...cruas].map(([curva, ps]) => {
    const [base, outras] = [naMelhor.get(curva), contraMelhor.get(curva) ?? []];
    const ateAli = base === undefined || outras.length < MIN_PASSAGENS;
    const perdas = ateAli ? ps.map((p) => p.delta_ms) : outras.map((p) => p.delta_ms - base);
    return { curva, ms: mediana(perdas)!, n: perdas.length, de: (ateAli ? dasValidas : dasLimpas).length, ateAli };
  }).sort((a, b) => a.curva - b.curva);
}

/** Das que ganham tempo, a que ganha mais. As que só se sabem contra a melhor até ali ficam de fora se houver outras:
 *  essa volta era mais lenta, e contra ela quase todas pareciam ganhar. */
export function curvaMelhor(curvas: CurvaMedida[]): CurvaMedida | null {
  const certas = curvas.filter((c) => !c.ateAli);
  const melhor = (certas.length ? certas : curvas).reduce<CurvaMedida | null>((a, c) => (a && a.ms <= c.ms ? a : c), null);
  return melhor && melhor.ms <= -MIN_PERDA_MS ? melhor : null;
}

/** O setor em que a melhor volta ficou mais longe do melhor do piloto nesse setor; null se não há nenhum. */
export function setorAGanhar(voltas: Pick<VoltaDebrief, "numero" | "tempo_ms" | "valida" | "s1_ms" | "s2_ms" | "s3_ms">[]): { setor: 1 | 2 | 3; ms: number } | null {
  const melhor = voltaMaisRapida(voltas);
  if (!melhor) return null;
  return ([1, 2, 3] as const).flatMap((setor) => {
    const [xs, na] = [voltas.filter((v) => v.valida && comTempo(v)).map((v) => v[`s${setor}_ms`] ?? 0).filter((x) => x > 0), melhor[`s${setor}_ms`] ?? 0];
    const ms = na > 0 && xs.length >= 2 ? na - Math.min(...xs) : 0;
    return ms >= MIN_PERDA_MS ? [{ setor, ms }] : [];
  }).reduce<{ setor: 1 | 2 | 3; ms: number } | null>((a, x) => (a && a.ms >= x.ms ? a : x), null);
}

export type DiferencaCurva = { em: "vmin" | "fundo" | "trava"; x: number };

/** As passagens de cada volta, todas com a perda contada do mesmo ponto. A app mede cada volta contra a
 *  mais rápida de todas as anteriores (`on_lap_closed` em live.rs), e essa vai mudando: num piloto que
 *  melhora, as voltas lentas do começo, medidas contra uma referência fraca, pareciam as melhores. À
 *  perda de uma volta junta-se por isso a da volta que lhe serviu de referência.
 *  Só são referência as voltas válidas, inteiras e sem boxes. A primeira não tem com que se comparar e
 *  fica sem perda (na app 0.2.1 e nas de antes, sem medidas). Se não se sabe contra que volta foi
 *  medida, a passagem fica de fora. */
export function passagensComparaveis<M extends Medida>(voltas: Volta<M>[], parou: (n: number) => boolean): Map<number, Passagem<M>[]> {
  const comparaveis = new Map<number, Passagem<M>[]>();
  let ref: { ms: number; base: (curva: number) => number | undefined } | null = null;
  let comecou = false;
  for (const v of voltas) {
    if (!v.valida || parou(v.numero)) continue;
    const medidas = v.corner_metrics ?? [];
    // Sem o tempo oficial, só é referência enquanto não houver uma volta que o tenha.
    const ms = comTempo(v) ? v.tempo_ms : Infinity;
    if (!medidas.some(comDelta)) {
      // Outra vez sem com que se comparar: a pista mudou de condição. A app tem uma referência para cada
      // uma (seca, seca e quente, chuva fraca, chuva forte) e daqui em diante não se sabe qual usou.
      if (comecou) break;
      comparaveis.set(v.numero, medidas.map((m) => ({ ...m, delta_ms: 0 })));
      ref = { ms, base: () => 0 };
      comecou = medidas.length > 0;
      continue;
    }
    // Medida mais tarde, contra uma volta que ainda estava para vir: também não serviu de referência.
    if (!ref) continue;
    const { base } = ref;
    const minhas: Passagem<M>[] = medidas.flatMap((m) => {
      const b = base(m.curva);
      return comDelta(m) && b !== undefined ? [{ ...m, delta_ms: m.delta_ms + b }] : [];
    });
    comparaveis.set(v.numero, minhas);
    comecou = true;
    // Duas sem tempo oficial: a mais rápida das duas só a app a soube.
    if (ms === Infinity && ref.ms === Infinity) break;
    if (ms < ref.ms) ref = { ms, base: (curva) => minhas.find((m) => m.curva === curva)?.delta_ms };
  }
  return comparaveis;
}

/** As passagens mais rápidas por uma curva (o terço em que menos perdeu, três ou mais) face às outras
 *  (três ou mais): a diferença das medianas em cada medida, só as que se notam e as que mais contam
 *  primeiro. É o que anda junto, não a causa. A travagem só entra `comTravagem` e sem as duvidosas. */
export function diferencasNaCurva(passagens: Omit<MedidaCurva, "curva">[], comTravagem: boolean): DiferencaCurva[] {
  const todas = passagens.filter((m): m is typeof m & { delta_ms: number } => numero(m.delta_ms)).sort((a, b) => a.delta_ms - b.delta_ms);
  if (todas.length < 2 * MIN_PASSAGENS) return [];
  const n = Math.max(MIN_PASSAGENS, Math.floor(todas.length / 3));
  const grupos = [todas.slice(0, n), todas.slice(n)];
  const face = (de: (m: (typeof todas)[number]) => number | null) => {
    const [a, b] = grupos.map((g) => numeros(g.map(de)));
    return a.length >= MIN_PASSAGENS && b.length >= MIN_PASSAGENS ? Math.round(mediana(a)! - mediana(b)!) : 0;
  };
  if (-face((m) => m.delta_ms) < MIN_ENTRE_GRUPOS_MS) return [];
  const vmin = face((m) => m.vmin_kmh);
  const fundo = face((m) => m.aceleracao_m);
  const trava = comTravagem ? face((m) => (travagemDuvidosa(m, todas.filter((x) => x !== m)) ? null : m.travagem_m)) : 0;
  return [
    ...(Math.abs(vmin) >= MIN_VMIN_KMH ? [{ em: "vmin" as const, x: vmin }] : []),
    ...(Math.abs(fundo) >= MIN_FUNDO_M ? [{ em: "fundo" as const, x: fundo }] : []),
    ...(Math.abs(trava) >= MIN_FUNDO_M && Math.abs(trava) <= MAX_TRAVAGEM_M ? [{ em: "trava" as const, x: trava }] : []),
  ];
}

/** Mais velocidade, a fundo mais cedo ou travar mais tarde: o que costuma dar tempo. */
export const ajuda = ({ em, x }: DiferencaCurva) => (em === "fundo" ? x < 0 : x > 0);

/** Por curva, o que muda quando ela lhe sai melhor: até duas diferenças, sendo pelo menos uma das que
 *  costumam dar tempo. Vazio: não há nada que sirva de conselho (repetir o que fez não era nenhum).
 *  `voltas` por ordem; `limpas` são as que se comparam. Como nos factos da equipa, a travagem só conta com
 *  os números `oficiais` das curvas: até à app 0.2.1 podia ficar medida metros à frente. */
export function ganhosPorCurva(voltas: VoltaDebrief[], limpas: VoltaDebrief[], parou: (n: number) => boolean, oficiais: boolean): (curva: number) => DiferencaCurva[] {
  const comparaveis = passagensComparaveis(voltas, parou);
  const passagens = juntarPorCurva(limpas.flatMap((v) => comparaveis.get(v.numero) ?? []));
  return (curva) => {
    const diferencas = diferencasNaCurva(passagens.get(curva) ?? [], oficiais);
    const boa = diferencas.find(ajuda);
    const outra = diferencas.find((x) => x !== boa);
    return boa ? diferencas.filter((x) => x === boa || x === outra) : [];
  };
}
