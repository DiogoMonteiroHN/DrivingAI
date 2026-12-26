/** Os factos do carro do piloto: combustível, bateria, pneus e travões, das linhas `lap_extras.carro` da
 *  sessão dele (docs/formatos/EXTRAS-DA-VOLTA.md). Só o que se mediu: a bateria compara-se com o máximo
 *  que ele próprio teve, nunca com uma capacidade nossa, e não há limites de temperatura nem de desgaste
 *  inventados. Uma medida que falta é "não se sabe" e cala o facto; nunca conta como 0.
 *  Funções puras (node --test). */
import type { Facto } from "./equipa-factos.ts";
import { type CarroDaVolta, gastoNaVolta } from "./extras-ecra.ts";

/** Os factos que vêm destes dados (e dos ficheiros das voltas, em `retas.ts`). */
const CHAVES = [
  "combustivel_sobra", "combustivel_partida", "bateria_vazia", "bateria_meta", "bateria_volta", "bateria_fim", "reta_gasta", "reta_vazia", "reta_tempo",
  "pneus_paragem", "pneus_fim", "pneus_lado", "pneu_quente", "travao_quente",
] as const;
export type ChaveCarro = (typeof CHAVES)[number];
export const doCarro = <F extends { chave: string }>(f: F): f is F & { chave: ChaveCarro } => (CHAVES as readonly string[]).includes(f.chave);

export type LinhaCarro = { numero: number; carro: CarroDaVolta };
export type EntradaCarro = {
  linhas: LinhaCarro[];
  /** Os números das voltas limpas (`voltasLimpas`) e o da última volta da sessão. */
  limpas: Set<number>; ultima: number;
  corrida: boolean; terminou: boolean; seco: boolean;
  /** O combustível que o setup da volta 1 diz, se se souber. */
  setupKg: number | null;
};

/** As rodas pela ordem do jogo, como nos textos (`roda_te`…). */
const RODA = ["te", "td", "fe", "fd"] as const;
/** Com menos voltas do que isto, uma estranha muda a conta. */
const MIN_VOLTAS = 5;
/** "Quase vazia": um décimo do máximo que ele teve, ou menos. A escolha é nossa. */
export const VAZIA_PCT = 10;
/** O setup só é o combustível de partida se bater certo com a primeira leitura: até isto acima dela (o que
 *  se gastou na volta de formação). */
const MAX_FORMACAO_KG = 2;
/** Diferença por volta, em pontos, para dizer que um lado se gasta mais (a mesma da voz entre compostos). */
const MIN_LADO_PCT = 0.2;
/** Em quantas das voltas a mesma roda ou o mesmo lado têm de estar à frente. */
const QUASE_SEMPRE = 0.75;
/** A temperatura dos pneus lê-se de grau em grau. A dos travões fica por afinar com voltas reais. */
const MIN_PNEU_C = 3;
const MIN_TRAVAO_C = 40;
/** Voltas no mesmo jogo de pneus para falar do desgaste com que ficou. */
const MIN_JOGO = 3;
/** Ficheiros que se leem para as retas: pneus, combustível e pista parecidos, e poucos pedidos. */
export const MAX_FICHEIROS = 8;

const num = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x);
const quatro = (x: unknown): x is number[] => Array.isArray(x) && x.length === 4 && x.every(num);
const ordenadas = (linhas: LinhaCarro[]) => [...linhas].sort((a, b) => a.numero - b.numero);

/** A mediana sem arredondar: a de `travagens.ts` arredonda às unidades (é para ms) e estragava kg, MJ e %. */
export function meio(xs: number[]): number | null {
  if (xs.length === 0) return null;
  const o = [...xs].sort((a, b) => a - b);
  const k = o.length >> 1;
  return o.length % 2 ? o[k] : (o[k - 1] + o[k]) / 2;
}

/** O máximo que a bateria teve nas pontas das voltas desta sessão (MJ); 0 se não se mediu nenhuma. As frases
 *  dizem que é o que teve na meta: ao longo da pista pode ter tido mais (`cheiaKj`, nas retas). */
export const bateriaCheia = (linhas: LinhaCarro[]): number =>
  Math.max(0, ...linhas.flatMap(({ carro: { ini, fim } }) => [ini?.ers_mj, fim?.ers_mj]).filter(num));

/** As voltas seguidas com o mesmo jogo de pneus. Um jogo nunca perde desgaste nem fica mais novo, e envelhece
 *  uma volta de cada vez; com uma volta por medir pelo meio não se sabe, e contam como dois. */
export function jogosDePneus(linhas: LinhaCarro[]): LinhaCarro[][] {
  const jogos: LinhaCarro[][] = [];
  for (const l of ordenadas(linhas)) {
    const f = l.carro.fim;
    if (!f || !quatro(f.desg)) continue;
    const jogo = jogos.at(-1);
    const antes = jogo?.at(-1);
    const a = antes?.carro.fim;
    const mesmo = jogo && antes && a && l.numero === antes.numero + 1 && a.comp === f.comp
      && !(num(f.idade) && num(a.idade) && (f.idade <= a.idade || (l.carro.boxes && f.idade > a.idade + 1))) && f.desg.every((x, i) => x >= a.desg![i]!);
    if (mesmo) jogo.push(l);
    else jogos.push([l]);
  }
  return jogos;
}

/** As voltas cujo ficheiro vale a pena ler para as retas: as últimas limpas do jogo de pneus que tem mais
 *  (empate: o último). Menos de três não chegam para nada. */
export function voltasParaRetas(linhas: LinhaCarro[], limpas: Set<number>): number[] {
  const maior = jogosDePneus(linhas).map((j) => j.filter((l) => limpas.has(l.numero) && !l.carro.boxes).map((l) => l.numero))
    .reduce<number[]>((a, b) => (b.length >= a.length ? b : a), []);
  return maior.length < 3 ? [] : maior.slice(-MAX_FICHEIROS);
}

type Junta = (especialista: Facto["especialista"], chave: ChaveCarro, valores: Facto["valores"], medidas: number | null, importancia: Facto["importancia"]) => void;

export function factosCarro(e: EntradaCarro): Facto[] {
  const factos: Facto[] = [];
  const linhas = ordenadas(e.linhas);
  const limpas = linhas.filter((l) => e.limpas.has(l.numero) && !l.carro.boxes);
  const junta: Junta = (especialista, chave, valores, medidas, importancia) => factos.push({ especialista, chave, valores, medidas, importancia });
  combustivel(e, linhas, limpas, junta);
  bateria(e, linhas, limpas, junta);
  pneus(e, linhas, limpas, junta);
  quentes(limpas, junta);
  return factos;
}

/** O que sobrou no depósito e com quanto podia ter partido para uma corrida igual. */
function combustivel(e: EntradaCarro, linhas: LinhaCarro[], limpas: LinhaCarro[], junta: Junta) {
  const ultima = linhas.at(-1);
  const kg = ultima?.carro.fim?.comb_kg;
  // Só com a última volta medida: o que havia três voltas antes não é o que sobrou.
  if (!e.corrida || !e.terminou || ultima?.numero !== e.ultima || !num(kg)) return;
  const gastos = limpas.flatMap(({ carro: { ini, fim } }) => (num(ini?.comb_kg) && num(fim?.comb_kg) && ini.comb_kg > fim.comb_kg ? [ini.comb_kg - fim.comb_kg] : []));
  if (gastos.length < MIN_VOLTAS) return;
  const porVolta = meio(gastos)!;
  junta("energia", "combustivel_sobra", { kg, n: Math.floor(kg / porVolta) }, gastos.length, 2);
  const kg0 = linhas[0].carro.ini?.comb_kg;
  if (!e.seco || linhas[0].numero !== 1 || !num(kg0)) return;
  // Com o setup a bater certo, é esse o número que o piloto escolhe, e o que falta foi antes da 1.ª leitura.
  const partiu = num(e.setupKg) && e.setupKg >= kg0 && e.setupKg - kg0 <= MAX_FORMACAO_KG ? e.setupKg : kg0;
  // O que gastou ou, se for mais, o que gastava sem as voltas devagar (Safety Car, trânsito); e uma volta de
  // margem, a que mais gastou.
  const preciso = Math.max(kg0 - kg, e.ultima * porVolta) + Math.max(...gastos) + (partiu - kg0);
  const valores = { chega: Math.ceil(preciso), partiu: Math.round(partiu), aMais: Math.floor((partiu - preciso) / porVolta) };
  if (valores.chega < valores.partiu) junta("energia", "combustivel_partida", valores, gastos.length, 3);
}

function bateria(e: EntradaCarro, linhas: LinhaCarro[], limpas: LinhaCarro[], junta: Junta) {
  const cheia = bateriaCheia(linhas);
  if (cheia <= 0) return;
  const pct = (mj: number) => Math.round((mj / cheia) * 100);
  const uso = limpas.filter((l) => num(l.carro.ers_gasto_mj) && num(l.carro.ers_mguk_mj)).map((l) => l.carro);
  if (uso.length >= 3) {
    junta("energia", "bateria_volta", {
      gasto: meio(uso.map((c) => c.ers_gasto_mj!))!, ganho: meio(uso.map((c) => c.ers_mguk_mj! + (c.ers_mguh_mj ?? 0)))!,
    }, uso.length, 1);
  }
  // O resto é só da corrida: numa volta de qualificação, chegar à meta sem bateria é o certo. Pela mesma
  // razão a última volta não conta. A volta em que entra nas boxes também não: lê-se antes de entrar.
  if (!e.corrida) return;
  const por = new Map(linhas.map((l) => [l.numero, l.carro]));
  const meta = linhas.flatMap(({ numero, carro }) => (num(carro.fim?.ers_mj) && numero !== e.ultima && !(carro.boxes && por.get(numero + 1)?.boxes !== false)
    ? [{ numero, pct: pct(carro.fim.ers_mj) }] : []));
  if (meta.length >= MIN_VOLTAS) {
    const vazias = meta.filter((m) => m.pct <= VAZIA_PCT);
    if (vazias.length >= 2) {
      junta("energia", "bateria_vazia", { n: vazias.length, total: meta.length, voltas: vazias.map((m) => m.numero).join(",") }, meta.length, vazias.length * 5 >= meta.length ? 3 : 2);
    }
  }
  // As percentagens só com a leitura da partida: sem ela, o máximo que se viu pode não ser o que ele teve.
  if (linhas[0].numero !== 1 || !num(linhas[0].carro.ini?.ers_mj)) return;
  if (meta.length >= MIN_VOLTAS) junta("energia", "bateria_meta", { pct: Math.round(meio(meta.map((m) => m.pct))!) }, meta.length, 1);
  const fim = por.get(e.ultima)?.fim?.ers_mj;
  if (e.terminou && num(fim) && pct(fim) > VAZIA_PCT) junta("energia", "bateria_fim", { pct: pct(fim) }, null, 2);
}

function pneus(e: EntradaCarro, linhas: LinhaCarro[], limpas: LinhaCarro[], junta: Junta) {
  const jogos = jogosDePneus(linhas);
  // A roda mais gasta quando se largou o jogo. É o que gastou, não o que ainda aguentava: isso não se sabe.
  const maisGasta = (chave: "pneus_paragem" | "pneus_fim", jogo: LinhaCarro[]) => {
    const { numero, carro } = jogo.at(-1)!;
    // As voltas que o jogo de pneus já tinha, de antes da corrida também: o desgaste também as conta.
    const lida = jogo.find((l) => num(l.carro.ini?.idade));
    if (jogo.length < MIN_JOGO || !lida) return;
    const desg = carro.fim!.desg as number[];
    const i = desg.indexOf(Math.max(...desg));
    junta("pneus", chave, { roda: RODA[i], pct: Math.round(desg[i]), n: lida.carro.ini!.idade! + 1 + numero - lida.numero, volta: numero }, null, 2);
  };
  if (e.corrida) {
    // "Na paragem" só quando houve uma: com duas não se sabia de qual se falava.
    if (jogos.length === 2 && jogos[1][0].numero === jogos[0].at(-1)!.numero + 1) maisGasta("pneus_paragem", jogos[0]);
    const ultimo = jogos.at(-1);
    if (e.terminou && ultimo?.at(-1)!.numero === e.ultima) maisGasta("pneus_fim", ultimo);
  }
  // O lado que se gasta mais por volta: a média das duas rodas de cada um.
  const gastos = limpas.flatMap((l) => {
    const g = gastoNaVolta(l.carro);
    return quatro(g) ? [{ esquerda: (g[0] + g[2]) / 2, direita: (g[1] + g[3]) / 2 }] : [];
  });
  if (gastos.length < MIN_VOLTAS) return;
  const [esq, dir] = [meio(gastos.map((g) => g.esquerda))!, meio(gastos.map((g) => g.direita))!];
  const [mais, menos] = esq > dir ? ["esquerda", "direita"] as const : ["direita", "esquerda"] as const;
  const quase = gastos.filter((g) => g[mais] > g[menos]).length >= QUASE_SEMPRE * gastos.length;
  if (quase && Math.abs(esq - dir) >= MIN_LADO_PCT) {
    junta("pneus", "pneus_lado", { lado: mais, mais: Math.max(esq, dir), menos: Math.min(esq, dir) }, gastos.length, 2);
  }
}

/** A roda que esteve mais quente em quase todas as voltas: nos pneus contra a do meio das outras três, nos
 *  travões contra a do mesmo eixo (os da frente aquecem sempre mais). Não se diz se é demais. */
function quentes(limpas: LinhaCarro[], junta: Junta) {
  const pneus = limpas.map((l) => l.carro.pneu_max_c).filter(quatro);
  if (pneus.length >= MIN_VOLTAS) {
    const vezes = RODA.map((_, i) => pneus.filter((t) => t.every((x, k) => k === i || t[i] > x)).length);
    const i = vezes.indexOf(Math.max(...vezes));
    const acima = meio(pneus.map((t) => t[i] - meio(t.filter((_, k) => k !== i))!))!;
    if (vezes[i] >= QUASE_SEMPRE * pneus.length && acima >= MIN_PNEU_C) {
      junta("pneus", "pneu_quente", { roda: RODA[i], c: Math.round(meio(pneus.map((t) => t[i]))!) }, pneus.length, 2);
    }
  }
  const travoes = limpas.map((l) => l.carro.travao_max_c).filter(quatro);
  if (travoes.length < MIN_VOLTAS) return;
  const [pior] = ([[0, 1], [2, 3]] as const).flatMap(([a, b]) => {
    const dif = travoes.map((t) => t[a] - t[b]);
    const m = meio(dif)!;
    const quase = dif.filter((x) => Math.sign(x) === Math.sign(m)).length >= QUASE_SEMPRE * dif.length;
    return quase && Math.abs(m) >= MIN_TRAVAO_C ? [{ roda: RODA[m > 0 ? a : b], c: Math.round(Math.abs(m) / 10) * 10 }] : [];
  }).sort((x, y) => y.c - x.c);
  if (pior) junta("sistemas", "travao_quente", pior, travoes.length, 2);
}
