import assert from "node:assert/strict";
import { test } from "node:test";
import {
  componentes, danos, distanciaAoLider, escala, escalaRodas, escritor, gastoNaVolta, ligado, linhasDoQuadro, passagens, podemChegar, pontas, porRoda, ritmoLadoALado,
  subidas,
  toquesNoLimitador, voltasDoCarro, type CarroDaVolta, type CarroQuadro,
} from "./extras-ecra.ts";

// Dados inventados para os testes: não são de ninguém.

test("passagens de caixa: onde, de que mudança para que mudança e a que rotação se subiu", () => {
  // 5 em 5 m: 3.ª, 4.ª, um buraco, 5.ª, ponto morto, 5.ª, 3.ª (duas de uma vez).
  const mu = [3, 3, 3, 4, 4, 4, null, 5, 0, 5, 3, 3];
  const rpm = [10000, 10800, 11900, 9000, 9500, 10000, 10500, 11000, 11000, 11000, 12000, 11500];
  const p = passagens(mu, 5, rpm, 5);
  assert.deepEqual(p, [
    { em: 15, de: 3, para: 4, rpm: 11900, rpmEm: 10 },
    { em: 50, de: 5, para: 3, rpm: null, rpmEm: 50 },
  ]);
  assert.deepEqual(passagens(mu, 5, undefined, 5).map((x) => x.rpm), [null, null]);
  // Pista comprida: a mudança vem de 10 em 10 m e a rotação de 5 em 5.
  assert.deepEqual(passagens([2, 2, 3], 10, [8000, 9000, 11000, 12000, 7000], 5), [{ em: 20, de: 2, para: 3, rpm: 12000, rpmEm: 15 }]);
});

test("a que rotação se sobe de cada mudança", () => {
  const s = (de: number, para: number, rpm: number | null) => ({ em: 0, de, para, rpm, rpmEm: 0 });
  assert.deepEqual(subidas([s(4, 5, 11800), s(2, 3, 11000), s(2, 3, 11500), s(5, 4, null), s(1, 3, 12000), s(3, 4, null)]), [
    { de: 2, para: 3, vezes: 2, media: 11250, min: 11000, max: 11500 },
    { de: 4, para: 5, vezes: 1, media: 11800, min: 11800, max: 11800 },
  ]);
});

test("limitador: parado no topo, a fundo, sem ser na mudança mais alta", () => {
  const n = 80;
  const [rpm, ac, mu]: [(number | null)[], (number | null)[], (number | null)[]] = [Array(n).fill(9000), Array(n).fill(100), Array(n).fill(3)];
  const poe = (de: number, valores: number[]) => valores.forEach((v, i) => (rpm[de + i] = v));
  poe(10, [11000, 11600, 12000, 12000, 11980, 12000, 11990, 12000, 12000]); // 30 m parada no topo: conta
  poe(30, [11800, 11850, 11900, 11950, 12000, 12000]); // a subir, e só 5 m no topo: não conta
  poe(45, [12000, 12000, 12000, 12000, 12000, 12000, 12000]); // sem ir a fundo: não conta
  for (let k = 45; k < 52; k++) ac[k] = 60;
  poe(60, Array(12).fill(12000)); // na mudança mais alta pode ser só a velocidade máxima
  for (let k = 60; k < 72; k++) mu[k] = 8;
  assert.deepEqual(toquesNoLimitador(rpm, 5, ac, mu, 5), [{ de: 60, ate: 90, mudanca: 3 }]);
  assert.equal(toquesNoLimitador(undefined, 5, ac, mu, 5), null);
  assert.equal(toquesNoLimitador([null, null], 5, ac, mu, 5), null);
  // Um buraco parte o bocado em dois, nenhum com 25 m.
  rpm[15] = null;
  assert.deepEqual(toquesNoLimitador(rpm, 5, ac, mu, 5), []);
});

test("asa aberta e modo de ultrapassagem: os bocados ligados, ou nada se não se mediu", () => {
  assert.deepEqual(ligado([0, 1, 1, null, 1, 0], 5), [[5, 15], [20, 25]]);
  assert.deepEqual(ligado([0, 0], 5), []);
  assert.equal(ligado([null, null], 5), null);
  assert.equal(ligado(undefined, 5), null);
});

test("escalas redondas, e a mesma para as quatro rodas", () => {
  assert.deepEqual(escala(83, 104), { min: 80, max: 110, grelha: [80, 90, 100, 110] });
  assert.deepEqual(escala(21.4, 23.2), { min: 21, max: 24, grelha: [21, 22, 23, 24] });
  assert.deepEqual(escala(95, 95), { min: 95, max: 95.1, grelha: [95, 95.1] });
  assert.deepEqual(escalaRodas([[90, null], [92, 95], [101, 104], [99, 100]]), { min: 90, max: 105, grelha: [90, 95, 100, 105] });
  assert.equal(escalaRodas([[null], [null], [null], [null]]), null);
  assert.deepEqual(pontas([null, 90, 95, null]), { ini: 90, fim: 95 });
  assert.deepEqual(pontas(undefined), { ini: null, fim: null });
});

test("rodas: pela ordem do ecrã (frente primeiro), com o que falta por saber", () => {
  assert.deepEqual(porRoda([1, 2, 3, null]), [3, null, 1, 2]);
  assert.equal(porRoda([null, null, null, null]), null);
  assert.equal(porRoda(undefined), null);
});

test("gasto na volta: só com o mesmo jogo de pneus no princípio e no fim", () => {
  const ini = { comp: 17, comp_real: 20, idade: 14, desg: [30, 31, 40, 41] };
  const fim = { comp: 17, comp_real: 20, idade: 15, desg: [32, 33.5, 43, 42] };
  const gasto = (i: object | undefined, f: object | undefined, boxes = false) => gastoNaVolta({ boxes, ini: i as never, fim: f as never });
  assert.deepEqual(gasto(ini, fim), [3, 1, 2, 2.5]);
  assert.deepEqual(gasto({ desg: [3, null, 1, 2] }, { desg: [null, 6, 2, 5] }), [1, 3, null, null]);
  assert.equal(gasto(undefined, fim), null);
  assert.equal(gasto(ini, undefined), null);
  assert.equal(gastoNaVolta(undefined), null);
  // Entrou e saiu das boxes na mesma volta: o fim é de outro jogo, e a diferença não é gasto nenhum.
  assert.equal(gasto(ini, { comp: 17, comp_real: 20, idade: 1, desg: [1, 1, 2, 2] }, true), null);
  // Jogo usado mais gasto do que o que saiu, com outra idade ou de outro composto.
  assert.equal(gasto({ ...ini, idade: 2, desg: [3, 3, 4, 4] }, { ...ini, idade: 9, desg: [20, 20, 25, 25] }, true), null);
  assert.equal(gasto({ ...ini, desg: [3, 3, 4, 4] }, { ...fim, comp: 16 }, true), null);
  assert.equal(gasto({ ...ini, desg: [3, 3, 4, 4] }, { ...fim, comp_real: 19 }, true), null);
  // Sem idade nem composto, um pneu que "desgastou" para menos diz que é outro jogo.
  assert.equal(gasto({ desg: [30, 31, 40, 41] }, { desg: [31, 32, 41, 5] }), null);
  // Passou pelas boxes e não trocou (um "drive-through"): é o mesmo jogo.
  assert.deepEqual(gasto(ini, fim, true), [3, 1, 2, 2.5]);
});

test("números na língua do piloto: vírgula, menos a sério e nunca menos zero", () => {
  const pt = escritor("pt-PT");
  assert.equal(pt(-0.1), "0");
  assert.equal(pt(-0), "0");
  assert.equal(pt(-0.04, 1), "0,0");
  assert.equal(pt(-0.4), "0");
  assert.equal(pt(-0.6), "−1");
  assert.equal(pt(-12.34, 1), "−12,3");
  assert.equal(pt(3.35, 2), "3,35");
  assert.equal(escritor("en-GB")(12480), "12,480");
});

test("danos: os que há, sem danos, ou nada se o jogo não disse", () => {
  const c: CarroDaVolta = { boxes: false, ini: { asa_fe: 0, caixa: 4 }, fim: { asa_fe: 12, asa_fd: 0, caixa: 5, avarias: 5, ice: 14, tc: 0 } };
  assert.deepEqual(danos(c), { pecas: [{ id: "asa_fe", ini: 0, fim: 12 }, { id: "caixa", ini: 4, fim: 5 }], avarias: ["drs", "partiu"] });
  assert.deepEqual(danos({ boxes: false, fim: { asa_t: 0 } }), { pecas: [], avarias: [] });
  assert.equal(danos({ boxes: false, fim: { idade: 4 } }), null);
  assert.equal(danos({ boxes: false }), null);
  assert.equal(danos(undefined), null);
  assert.deepEqual(componentes(c), [{ id: "ice", ini: null, fim: 14 }, { id: "tc", ini: null, fim: 0 }]);
  assert.deepEqual(componentes({ boxes: false }), []);
});

const EU: CarroQuadro = {
  carro: 0, ia: false, eu: true, equipa: 478, grelha: 3, pos: 2, estado: 3, paragens: 1, pen_s: 5, avisos: 1,
  voltas: {
    t: [95000, 91000, 90500, 108000, 92000, 90000], s1: [31000, 30000, 29900, 30100, 31000, 29500], s2: [34000, 33500, 33400, 33600, 33600, 33300], s3: [30000, 27500, 27200, null, 27400, 27200],
    ok: [1, 1, 1, 1, 1, 0], meta: [95000, 186000, 276500, 384500, 476500, 566500], comp: [16, 16, 16, 16, 18, 18], idade: [1, 2, 3, 4, 1, 2], box: [0, 0, 0, 1, 1, 1],
  },
};
const OUTRO: CarroQuadro = {
  carro: 6, ia: true, equipa: 477, grelha: 1, pos: 1, estado: 3, paragens: 0,
  voltas: { t: [93000, 90800, 90700, 90900, 90600, 90100], meta: [93000, 183800, 274500, 365400, 456000, 546100], comp: [17, 17, 17, 17, 17, 17] },
};

test("quadro: melhor volta e setores das válidas, ritmo sem a primeira nem as de boxes, pneus e posição", () => {
  const [lider, eu] = linhasDoQuadro([EU, OUTRO, { carro: 9, ia: false }]);
  assert.equal(lider.carro, 6);
  assert.deepEqual(lider.melhor, { ms: 90100, volta: 6 });
  assert.deepEqual(lider.setores, [null, null, null]);
  assert.deepEqual(lider.ritmo, { ms: 90700, voltas: 5 });
  assert.deepEqual(lider.pneus, [{ comp: 17, voltas: 6 }]);
  // A volta 6 foi anulada: nem melhor volta, nem setores. A 4 (parou) e a 5 (saiu) não contam para o ritmo.
  assert.deepEqual(eu.melhor, { ms: 90500, volta: 3 });
  assert.deepEqual(eu.setores, [29900, 33400, 27200]);
  assert.equal(eu.ritmo, null, "só duas voltas de ritmo");
  assert.deepEqual(eu.pneus, [{ comp: 16, voltas: 4 }, { comp: 18, voltas: 2 }]);
  assert.deepEqual(voltasDoCarro(EU).map((v) => v.boxes), [false, false, false, true, true, false]);
  assert.deepEqual([eu.pos, eu.grelha, eu.paragens, eu.penS, eu.avisos, eu.estado], [2, 3, 1, 5, 1, 3]);
  // Um carro sem nada: nada se inventa.
  const vazio = linhasDoQuadro([{ carro: 9, ia: false }])[0];
  assert.deepEqual([vazio.pos, vazio.melhor, vazio.ritmo, vazio.pneus, vazio.paragens, vazio.penS, vazio.voltas], [null, null, null, [], null, null, []]);
  // Mesmo composto com jogo novo (a idade volta atrás) é outro jogo.
  assert.deepEqual(linhasDoQuadro([{ carro: 1, ia: false, voltas: { comp: [16, 16, 16], idade: [5, 6, 1] } }])[0].pneus, [{ comp: 16, voltas: 2 }, { comp: 16, voltas: 1 }]);
});

test("distância ao líder: na última volta dos dois; voltas a menos só com a corrida acabada", () => {
  assert.deepEqual([...distanciaAoLider([EU, OUTRO], true)], [[0, { ms: 20400 }]]);
  const dobrado: CarroQuadro = { carro: 3, ia: false, pos: 3, estado: 3, voltas: { meta: [96000, 190000, 285000, 380000] } };
  assert.deepEqual(distanciaAoLider([OUTRO, dobrado], true).get(3), { voltas: 2 });
  assert.deepEqual(distanciaAoLider([OUTRO, dobrado], false).get(3), { ms: 14600 });
  // Quem desistiu não está "a N voltas"; sem líder ou sem instantes não se diz nada.
  assert.equal(distanciaAoLider([OUTRO, { ...dobrado, estado: 7 }], true).size, 0);
  assert.equal(distanciaAoLider([EU], true).size, 0);
  assert.equal(distanciaAoLider([OUTRO, { carro: 4, ia: false, pos: 4 }], true).size, 0);
});

test("ritmo volta a volta: a escala não se estraga com uma ida às boxes", () => {
  const r = ritmoLadoALado(voltasDoCarro(EU), voltasDoCarro(OUTRO));
  assert.ok(r);
  assert.equal(r.voltas.length, 6);
  assert.equal(r.voltas[2].difMs, -200);
  // Nem a primeira volta (95,0) nem as de boxes (108,0 e 92,0) contam para o topo.
  assert.deepEqual([r.min, r.max], [90000, 91000]);
  const soUma = ritmoLadoALado(voltasDoCarro(EU).slice(0, 1), []);
  assert.deepEqual([soUma?.min, soUma?.max], [95000, 95000]);
  assert.equal(ritmoLadoALado([], []), null);
  assert.equal(ritmoLadoALado(voltasDoCarro(EU), [])?.voltas[0].difMs, null);
});

test("os dados do carro podem ainda vir do PC: só no F1 25 e enquanto a app os guarda (14 dias)", () => {
  const agora = Date.parse("2026-12-26T12:00:00Z");
  const sessao = (created_at: string, jogo = "f1-25") => ({ jogo, created_at });
  assert.equal(podemChegar(sessao("2026-12-26T11:59:00.123456+00:00"), agora), true);
  assert.equal(podemChegar(sessao("2026-12-12T12:00:01Z"), agora), true);
  assert.equal(podemChegar(sessao("2026-12-12T12:00:00Z"), agora), false, "a app já os deitou fora");
  assert.equal(podemChegar(sessao("2026-12-26T11:59:00Z", "iracing"), agora), false, "os outros jogos não os têm");
  // Uma data que não se lê, ou o relógio do servidor uns segundos à frente, não estraga a página.
  assert.equal(podemChegar(sessao(""), agora), false);
  assert.equal(podemChegar(sessao("2026-12-26T12:00:05Z"), agora), true);
});
