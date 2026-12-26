// Todos os números são inventados: a corrida com os dados do carro de `equipa-exemplo.ts`, mudada em cada caso.
import assert from "node:assert/strict";
import { test } from "node:test";
import { bateriaCheia, type EntradaCarro, factosCarro, jogosDePneus, type LinhaCarro, meio, voltasParaRetas } from "./carro-factos.ts";
import { linhasExemplo } from "./equipa-exemplo.ts";
import type { CarroDaVolta } from "./extras-ecra.ts";

const LIMPAS = [2, 3, 4, 5, 8, 9, 10, 11, 12, 13, 14];
const BASE: EntradaCarro = { linhas: linhasExemplo, limpas: new Set(LIMPAS), ultima: 14, corrida: true, terminou: true, seco: true, setupKg: 24 };
const factos = (mais: Partial<EntradaCarro> = {}) => Object.fromEntries(factosCarro({ ...BASE, ...mais }).map((f) => [f.chave, f.valores]));
const chaves = (mais: Partial<EntradaCarro> = {}) => Object.keys(factos(mais)).sort();
const TODAS = chaves();
/** As linhas com algumas voltas mudadas (`undefined` tira a chave) ou, com null, sem elas. */
const com = (mudar: (n: number, c: CarroDaVolta) => Partial<CarroDaVolta> | null): LinhaCarro[] => linhasExemplo.flatMap(({ numero, carro }) => {
  const m = mudar(numero, carro);
  return m ? [{ numero, carro: { ...carro, ...m } }] : [];
});
const menos = (...tirar: string[]) => TODAS.filter((c) => !tirar.includes(c));

test("a corrida inventada: cada conta bate certo com o que lá está", () => {
  assert.deepEqual(factos(), {
    combustivel_sobra: { kg: 6.8, n: 5 },
    // 14 × 1,2 gastos, mais uma volta de margem, mais os 0,4 que faltavam na primeira leitura: 18,4.
    // A mais: os 5,6 kg que não eram precisos, em voltas de 1,2, sem contar a incompleta.
    combustivel_partida: { chega: 19, partiu: 24, aMais: 4 },
    bateria_volta: { gasto: 5.2, ganho: 5 },
    // Fora ficam a 6 (entrou nas boxes) e a 14 (a última).
    bateria_vazia: { n: 4, total: 12, voltas: "2,3,5,9" },
    bateria_meta: { pct: 39 },
    bateria_fim: { pct: 24 },
    pneus_paragem: { roda: "te", pct: 14, n: 6, volta: 6 },
    pneus_fim: { roda: "te", pct: 19, n: 8, volta: 14 },
    pneus_lado: { lado: "esquerda", mais: 2.2, menos: 1.6 },
    pneu_quente: { roda: "te", c: 101 },
    travao_quente: { roda: "fe", c: 80 },
  });
  assert.equal(bateriaCheia(linhasExemplo), 3.8);
});

test("a mediana daqui não arredonda: 1,2 e 1,3 kg são 1,25", () => {
  assert.equal(meio([1.3, 1.2]), 1.25);
  assert.equal(meio([3, 1, 2]), 2);
  assert.equal(meio([]), null);
});

test("sem dados, ou com todas as medidas em falta: nada, e nunca um 0", () => {
  assert.deepEqual(factosCarro({ ...BASE, linhas: [] }), []);
  // Uma sessão de outro jogo só traz a rotação do motor.
  assert.deepEqual(factosCarro({ ...BASE, linhas: linhasExemplo.map(({ numero }) => ({ numero, carro: { boxes: false, rpm_max: 12_000 } })) }), []);
  assert.deepEqual(factosCarro({ ...BASE, linhas: linhasExemplo.map(({ numero }) => ({ numero, carro: { boxes: false, ini: {}, fim: { desg: [null, null, null, null] }, pneu_max_c: [null, null, null, null] } })) }), []);
});

test("um F2 não tem bateria: o resto fica", () => {
  const f2 = com((_, { ini, fim }) => ({
    ini: { ...ini, ers_mj: undefined }, fim: { ...fim, ers_mj: undefined }, ers_gasto_mj: undefined, ers_mguk_mj: undefined, ers_mguh_mj: undefined,
  }));
  assert.deepEqual(chaves({ linhas: f2 }), TODAS.filter((c) => !c.startsWith("bateria_")));
});

test("um carro sem o segundo motor elétrico recupera só com o que tem", () => {
  assert.deepEqual(factos({ linhas: com(() => ({ ers_mguh_mj: undefined })) }).bateria_volta, { gasto: 5.2, ganho: 3.1 });
  assert.equal(factos({ linhas: com(() => ({ ers_mguk_mj: undefined })) }).bateria_volta, undefined);
});

test("combustível: uma corrida inacabada, sem a última volta, com poucas voltas ou de treino não diz o que sobrou", () => {
  const sem = menos("combustivel_sobra", "combustivel_partida");
  assert.deepEqual(chaves({ terminou: false }), menos("combustivel_sobra", "combustivel_partida", "bateria_fim", "pneus_fim"));
  assert.deepEqual(chaves({ linhas: com((n) => (n === 14 ? null : {})) }), menos("combustivel_sobra", "combustivel_partida", "bateria_fim", "pneus_fim"));
  assert.deepEqual(chaves({ linhas: com((n, c) => (n < 11 ? { ini: { ...c.ini, comb_kg: undefined } } : {})) }), sem);
  assert.deepEqual(chaves({ corrida: false }), ["bateria_volta", "pneu_quente", "pneus_lado", "travao_quente"]);
});

test("combustível: à chuva gasta-se outra coisa, e sem a partida não se sabe com quanto saiu", () => {
  assert.deepEqual(chaves({ seco: false }), menos("combustivel_partida"));
  assert.deepEqual(chaves({ linhas: com((n) => (n === 1 ? null : {})) }), menos("combustivel_partida", "bateria_vazia", "bateria_meta", "bateria_fim"));
  assert.equal(factos({ linhas: com((n, c) => (n === 1 ? { ini: { ...c.ini, comb_kg: undefined } } : {})) }).combustivel_partida, undefined);
});

test("combustível à partida: o setup só conta se bater certo com a primeira leitura, e nunca se promete menos do que gastou", () => {
  // Sem o setup, ou com um que não é o desta corrida, conta o que lá estava: 23,6.
  for (const setupKg of [null, 60, 20]) assert.deepEqual(factos({ setupKg }).combustivel_partida, { chega: 18, partiu: 24, aMais: 4 }, String(setupKg));
  // Quatro voltas atrás do Safety Car, a gastar metade: conta o que gastava sem ele.
  let kg = 23.6;
  const devagar = com((n, c) => {
    const [ini, gasto] = [kg, n >= 9 && n <= 12 ? 0.6 : 1.2];
    kg = ini - gasto;
    return { ini: { ...c.ini, comb_kg: ini }, fim: { ...c.fim, comb_kg: kg } };
  });
  assert.equal(factos({ linhas: devagar }).combustivel_partida.chega, 19);
  // Saiu com o que precisava: não há nada a dizer.
  const justo = com((_, { ini, fim }) => ({ ini: { ...ini, comb_kg: ini!.comb_kg! - 6 }, fim: { ...fim, comb_kg: fim!.comb_kg! - 6 } }));
  assert.deepEqual(factos({ linhas: justo, setupKg: 18 }).combustivel_sobra, { kg: 6.8 - 6, n: 0 });
  assert.equal(factos({ linhas: justo, setupKg: 18 }).combustivel_partida, undefined);
});

test("bateria: a leitura antes de entrar nas boxes e a da última volta não são de passar na meta", () => {
  // A 6 entrou nas boxes quase vazia: não conta. A 7 saiu delas e passou na meta: conta.
  const boxes = com((n, c) => (n === 6 || n === 7 ? { fim: { ...c.fim, ers_mj: 0.1 } } : {}));
  assert.equal(factos({ linhas: boxes }).bateria_vazia.voltas, "2,3,5,7,9");
  // Sem a linha da volta seguinte não se sabe se a 7 era de entrar ou de sair.
  assert.equal(factos({ linhas: boxes.filter((l) => l.numero !== 8) }).bateria_vazia.voltas, "2,3,5,9");
  // Gastar tudo na última volta é o certo.
  const fim = factos({ linhas: com((n, c) => (n === 14 ? { fim: { ...c.fim, ers_mj: 0.1 } } : {})) });
  assert.deepEqual([fim.bateria_vazia.voltas, fim.bateria_fim], ["2,3,5,9", undefined]);
  // Uma só volta quase vazia não é hábito nenhum.
  assert.equal(factos({ linhas: com((n, c) => (n === 3 ? {} : { fim: { ...c.fim, ers_mj: 2 } })) }).bateria_vazia, undefined);
});

test("bateria: sem a leitura da partida o máximo pode ser outro, e as percentagens não se dizem", () => {
  assert.deepEqual(chaves({ linhas: com((n, c) => (n === 1 ? { ini: { ...c.ini, ers_mj: undefined } } : {})) }), menos("bateria_meta", "bateria_fim", "bateria_vazia"));
});

test("jogos de pneus: outro composto, mais novos, com menos desgaste, ou uma volta por medir pelo meio", () => {
  const voltas = (ls: LinhaCarro[]) => jogosDePneus(ls).map((j) => j.map((l) => l.numero));
  assert.deepEqual(voltas(linhasExemplo), [[1, 2, 3, 4, 5, 6], [7, 8, 9, 10, 11, 12, 13, 14]]);
  assert.deepEqual(voltas([...linhasExemplo].reverse()), voltas(linhasExemplo), "a ordem com que chegam não conta");
  assert.deepEqual(voltas(com((n) => (n === 4 ? null : {}))), [[1, 2, 3], [5, 6], [7, 8, 9, 10, 11, 12, 13, 14]]);
  // O mesmo composto: vê-se pela idade; sem ela, pelo desgaste.
  const igual = com((_, { ini, fim }) => ({ ini: { ...ini, comp: 17 }, fim: { ...fim, comp: 17 } }));
  assert.equal(voltas(igual).length, 2);
  assert.equal(voltas(igual.map(({ numero, carro }) => ({ numero, carro: { ...carro, fim: { ...carro.fim, idade: undefined } } }))).length, 2);
  // Um jogo já usado, mais velho e mais gasto do que o que saiu.
  const usado = igual.map((l) => (l.numero < 7 ? l : { ...l, carro: { ...l.carro, fim: { ...l.carro.fim, idade: l.carro.fim!.idade! + 9, desg: l.carro.fim!.desg!.map((x) => x! + 20) } } }));
  assert.equal(voltas(usado).length, 2);
});

test("pneus: com duas paragens não se diz 'na paragem', e as voltas contam as que o jogo já trazia", () => {
  const duas = com((n, c) => (n >= 11 ? { ini: { ...c.ini, comp: 16, idade: n - 11 }, fim: { ...c.fim, comp: 16, idade: n - 11 } } : {}));
  assert.deepEqual([factos({ linhas: duas }).pneus_paragem, factos({ linhas: duas }).pneus_fim.n], [undefined, 4]);
  // O segundo jogo vinha da qualificação com três voltas.
  const usado = com((n, c) => (n >= 7 ? { ini: { ...c.ini, idade: c.ini!.idade! + 3 }, fim: { ...c.fim, idade: c.fim!.idade! + 3 } } : {}));
  assert.equal(factos({ linhas: usado }).pneus_fim.n, 11);
  // Sem a idade não se sabe quantas voltas tinham.
  assert.equal(factos({ linhas: com((_, c) => ({ ini: { ...c.ini, idade: undefined } })) }).pneus_fim, undefined);
  // Um jogo com duas voltas ainda não diz nada.
  const curto = com((n, c) => (n >= 13 ? { ini: { ...c.ini, comp: 16, idade: n - 13 }, fim: { ...c.fim, comp: 16, idade: n - 13 } } : {}));
  assert.equal(factos({ linhas: curto }).pneus_fim, undefined);
});

test("o lado, o pneu e o travão: só com diferença que se note e em quase todas as voltas", () => {
  const desg = (por: number[]) => com((_, c) => ({ fim: { ...c.fim, desg: c.ini!.desg!.map((x, i) => x! + por[i]) } }));
  assert.equal(factos({ linhas: desg([2, 1.9, 2, 1.9]) }).pneus_lado, undefined, "0,1 ponto não se nota");
  assert.equal(factos({ linhas: desg([1.4, 2.4, 1.4, 2.4]) }).pneus_lado.lado, "direita");
  // Metade das voltas para cada lado.
  const troca = com((n, c) => ({ fim: { ...c.fim, desg: c.ini!.desg!.map((x, i) => x! + ((i + n) % 2 ? 1 : 3)) } }));
  assert.equal(factos({ linhas: troca }).pneus_lado, undefined);
  for (const pneu_max_c of [[95, 94, 93, 93], [101, 101, 94, 93]]) assert.equal(factos({ linhas: com(() => ({ pneu_max_c })) }).pneu_quente, undefined, String(pneu_max_c));
  // Os travões da frente são sempre os mais quentes: compara-se com o do mesmo eixo.
  assert.equal(factos({ linhas: com(() => ({ travao_max_c: [500, 480, 900, 880] })) }).travao_quente, undefined);
  assert.deepEqual(factos({ linhas: com(() => ({ travao_max_c: [500, 575, 900, 880] })) }).travao_quente, { roda: "td", c: 80 });
});

test("as voltas para as retas: as últimas oito limpas do jogo com mais, sem as das boxes", () => {
  assert.deepEqual(voltasParaRetas(linhasExemplo, new Set(LIMPAS)), [8, 9, 10, 11, 12, 13, 14]);
  // A 7 saiu das boxes: mesmo que passasse por limpa, não entra.
  assert.deepEqual(voltasParaRetas(linhasExemplo, new Set([...LIMPAS, 7])), [8, 9, 10, 11, 12, 13, 14]);
  assert.deepEqual(voltasParaRetas(linhasExemplo, new Set([2, 3, 4, 9, 10, 11])), [9, 10, 11], "empate: o último jogo");
  assert.deepEqual(voltasParaRetas(linhasExemplo, new Set([2, 3, 9, 10])), []);
  const longa = Array.from({ length: 20 }, (_, i): LinhaCarro => ({ numero: i + 1, carro: { boxes: false, fim: { comp: 18, desg: [i, i, i, i] } } }));
  assert.deepEqual(voltasParaRetas(longa, new Set(longa.map((l) => l.numero))), [13, 14, 15, 16, 17, 18, 19, 20]);
  assert.deepEqual(voltasParaRetas([], new Set(LIMPAS)), []);
});
