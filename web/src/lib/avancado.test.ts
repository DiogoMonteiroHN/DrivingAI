import { test } from "node:test";
import assert from "node:assert/strict";
import {
  amostrar, bateCerto, completa, condicaoCrua, criarLimite, curvasLadoALado, diferencaAcumulada, falhas, idDeVolta,
  lerReferencia, mapaPorDistancia, mediasPorComposto, medirLado, mesmaPista, numerosDaVolta, semCurva, parPorDefeito, passoDaGrelha,
  servemDeComparacao, tempoNoTroco, trocosComuns, trocosDaVolta, type VoltaDaLista,
} from "./avancado.ts";
import { medirNoTroco } from "./duelo.ts";
import type { Amostra } from "./volta-ficheiro.ts";
import type { Mapa } from "./mapa.ts";

const am = (d: number, t: number, x: Partial<Amostra> = {}): Amostra => ({ d, t, kmh: 180, acel: 1, trav: 0, vol: 0, mudanca: 5, ...x });

test("grelha: valores a meio do caminho, e a mudança nunca é um valor entre duas", () => {
  const s = [
    am(0, 0, { kmh: 100, acel: 0, trav: 1, vol: -0.5, mudanca: 3 }),
    am(10, 400, { kmh: 200, acel: 1, trav: 0, vol: 0.5, mudanca: 4 }),
  ];
  assert.deepEqual(amostrar(s, 10, 5), {
    t: [0, 200, 400], v: [100, 150, 200], ac: [0, 50, 100], tr: [100, 50, 0], mu: [3, 3, 4], vo: [-50, 0, 50],
  });
});

test("grelha: uma falha de mais de 50 m fica vazia; volante sempre a zero não se desenha", () => {
  const g = amostrar([am(0, 0), am(20, 400), am(80, 1600), am(100, 2000)], 100, 20);
  assert.deepEqual(g.t, [0, 400, null, null, 1600, 2000]);
  assert.equal(g.vo, null);
  // A primeira amostra muito depois da meta: o princípio fica vazio.
  assert.deepEqual(amostrar([am(60, 0), am(80, 400), am(100, 800)], 100, 20).t, [null, null, null, 0, 400, 800]);
});

test("grelha: na meta vale a amostra mais perto, com o tempo acertado pela velocidade", () => {
  // 180 km/h = 20 ms por metro. A 1.ª amostra vem a 4 m (80 ms) e a última a 97 m (1940 ms).
  const a = amostrar([am(4, 80), am(50, 1000), am(97, 1940)], 100, 5);
  assert.deepEqual([a.t[0], a.t[1], a.t[19], a.t[20]], [0, 100, 1900, 2000]);
  assert.deepEqual([a.v[0], a.v[20]], [180, 180]);
  // A mesma volta com outras amostras: diferença zero de uma ponta à outra.
  const b = amostrar([am(0, 0), am(48, 960), am(96, 1920)], 100, 5);
  assert.deepEqual(diferencaAcumulada(a.t, b.t), Array(21).fill(0));
});

test("grelha: 5 m até 7,5 km; Nordschleife (20 832 m) a 14 m", () => {
  assert.equal(passoDaGrelha(5412), 5);
  assert.equal(passoDaGrelha(7500), 5);
  assert.equal(passoDaGrelha(20_832), 14);
});

test("diferença acumulada: positiva quando a volta escolhida vai atrás", () => {
  assert.deepEqual(diferencaAcumulada([0, 210, null, 640], [0, 200, 400, 660]), [0, 10, null, -20]);
});

test("falhas e volta completa (98 % da pista medida)", () => {
  const s = Array.from({ length: 101 }, (_, i) => am(i * 10, i * 200));
  assert.deepEqual(falhas(s, 1000), []);
  assert.equal(completa(s, 1000), true);
  // Faltam os 60 m do fim (6 %): incompleta.
  assert.deepEqual(falhas(s.slice(0, 95), 1000), [[940, 1000]]);
  assert.equal(completa(s.slice(0, 95), 1000), false);
  assert.deepEqual(falhas([], 1000), [[0, 1000]]);
  // O mesmo buraco numa pista de 5 km é 1,2 %: conta como completa.
  const longa = Array.from({ length: 495 }, (_, i) => am(i * 10, i * 200));
  assert.equal(completa(longa, 5000), true);
});

test("números da volta: percentagens do tempo e passagens de caixa sem o ponto morto", () => {
  const s = [
    am(0, 0, { kmh: 200, mudanca: 3 }), // 400 ms a fundo
    am(20, 400, { kmh: 312.4, acel: 0.5, mudanca: 4 }), // 100 ms a meio
    am(40, 500, { acel: 0, trav: 0.8, mudanca: 0 }), // 300 ms a travar
    am(60, 800, { acel: 0.05, trav: 0.02, mudanca: 5 }), // 200 ms sem pedais
    am(80, 1000, { mudanca: 5 }),
  ];
  // 3→4 e 4→5 (o 0 a meio não conta): 2 passagens.
  assert.deepEqual(numerosDaVolta(s, 80), { vmaxKmh: 312, aFundoPct: 40, aTravarPct: 30, semPedaisPct: 20, passagens: 2 });
  assert.equal(numerosDaVolta(s, 200), null, "metade da pista não dá totais");
});

/** 1000 m a 50 m/s (20 ms por metro), com uma curva: trava aos `trava` m, mínima aos 450 m,
 *  acelerador a fundo aos `acelera` m. Entre a travagem e o acelerador anda a `kmh`. */
function volta(trava: number, acelera: number, kmh: number): Amostra[] {
  const s: Amostra[] = [];
  let t = 0;
  for (let d = 0; d <= 1000; d++) {
    const dentro = d >= trava && d < acelera;
    const v = d === 450 ? kmh - 2 : dentro ? kmh : 180;
    s.push(am(d, Math.round(t), { kmh: v, acel: dentro ? 0 : 1, trav: dentro && d < 450 ? 0.9 : 0, mudanca: dentro ? 3 : 7 }));
    t += dentro ? 3600 / kmh : 20;
  }
  return s;
}

test("curva a curva: as duas voltas no mesmo troço, contas à mão", () => {
  const troco = { curva: 8, w0: 350, w1: 600 };
  // A (90 km/h = 40 ms/m): trava aos 400, acelera aos 500 → 50 m a 20 + 100 a 40 + 100 a 20 = 7000 ms.
  const a = volta(400, 500, 90);
  assert.deepEqual(medirLado(a, troco), { pedal: "trava", travagemM: 400, entradaKmh: 180, vminKmh: 88, saidaKmh: 180, aceleracaoM: 500, mudanca: 3, ms: 7000 });
  // B: trava aos 410 e acelera aos 490 → 80 m a 40 e 170 m a 20 = 6600 ms.
  const [c] = curvasLadoALado(a, volta(410, 490, 90), [troco]);
  assert.equal(c.b?.travagemM, 410);
  assert.equal(c.b?.aceleracaoM, 490);
  assert.equal(c.difMs, 400);
  assert.equal(c.apice, 450);
  // As mesmas medidas do Duelo.
  const duelo = medirNoTroco(a, troco);
  assert.deepEqual([c.a.travagemM, c.a.vminKmh, c.a.aceleracaoM, c.a.ms], [duelo?.travagemM, duelo?.vminKmh, duelo?.aceleracaoM, duelo?.trocoMs]);
  assert.equal(tempoNoTroco(a, 0, 1000), 100 * 40 + 900 * 20);
});

test("curva a curva: sem chegar a fundo no troço, a travagem mede-se na mesma", () => {
  // O troço acaba aos 480 m e só se acelera aos 500 (a curva seguinte vem logo a seguir).
  const m = medirLado(volta(400, 500, 90), { curva: 14, w0: 350, w1: 480 });
  assert.deepEqual([m.travagemM, m.aceleracaoM, m.vminKmh], [400, null, 88]);
});

test("curva a curva: um pacote com o travão a 5 % não é uma travagem nova", () => {
  const troco = { curva: 8, w0: 350, w1: 600 };
  const a = volta(400, 500, 90);
  assert.equal(medirLado(a.map((x) => (x.d === 440 ? { ...x, trav: 0.05 } : x)), troco).travagemM, 400);
  // Nem um toque de 40 ms (2 m) no travão muito antes é o ponto de travagem.
  assert.equal(medirLado(a.map((x) => (x.d === 360 || x.d === 361 ? { ...x, trav: 0.3 } : x)), troco).travagemM, 400);
  // E um toque no acelerador a meio da curva (40 ms) não é acelerar a fundo.
  assert.equal(medirLado(a.map((x) => (x.d === 460 ? { ...x, acel: 1 } : x)), troco).aceleracaoM, 500);
});

test("curva a curva: duas travagens no mesmo troço não têm um ponto só", () => {
  // Trava dos 360 aos 380, larga 40 m (800 ms) e trava outra vez dos 420 em diante.
  const s = volta(420, 500, 90).map((x) => (x.d >= 360 && x.d < 380 ? { ...x, trav: 0.8, acel: 0 } : x));
  const m = medirLado(s, { curva: 8, w0: 350, w1: 600 });
  assert.deepEqual([m.pedal, m.travagemM], ["trava", null]);
  // Já a travar 100 m antes do troço (vem da curva anterior): também não.
  assert.deepEqual([medirLado(volta(200, 500, 90), { curva: 8, w0: 350, w1: 600 })].map((x) => [x.pedal, x.travagemM]), [["trava", null]]);
});

test("curva a curva: levantar o pé não é travar", () => {
  const troco = { curva: 11, w0: 350, w1: 600 };
  const semTravao = volta(400, 500, 150).map((x) => ({ ...x, trav: 0 }));
  const m = medirLado(semTravao, troco);
  assert.deepEqual([m.pedal, m.travagemM, m.aceleracaoM], ["levanta", 400, 500]);
  // Com um toque no travão não se sabe: nem uma coisa nem outra.
  const toque = semTravao.map((x) => (x.d === 420 ? { ...x, trav: 0.3 } : x));
  assert.deepEqual([medirLado(toque, troco).pedal, medirLado(toque, troco).travagemM], [null, null]);
  // Sem largar o acelerador: a fundo, e sem ponto onde volta a acelerar.
  const f = medirLado(semTravao.map((x) => ({ ...x, acel: 1 })), troco);
  assert.deepEqual([f.pedal, f.travagemM, f.aceleracaoM], ["fundo", null, null]);
});

test("só reta: sem travar e sem perder 20 km/h", () => {
  const a = volta(400, 500, 170); // trava, e perde 12 km/h
  assert.equal(semCurva(a, 0, 390), true);
  assert.equal(semCurva(a, 0, 600), false, "travou");
  assert.equal(semCurva(a.map((x) => ({ ...x, trav: 0 })), 0, 600), true);
  assert.equal(semCurva(volta(400, 500, 150).map((x) => ({ ...x, trav: 0 })), 0, 600), false, "perdeu 32 km/h");
});

test("curva a curva: sem amostras no troço não há medida nem diferença", () => {
  const troco = { curva: 8, w0: 350, w1: 600 };
  const a = volta(400, 500, 90);
  const comBuraco = a.filter((x) => x.d < 420 || x.d > 480);
  const [c] = curvasLadoALado(a, comBuraco, [troco]);
  assert.equal(c.b?.ms, null);
  assert.equal(c.b?.vminKmh, null);
  assert.equal(c.difMs, null);
  assert.equal(curvasLadoALado(a, null, [troco])[0].b, null);
});

test("troços: os da volta com mais curvas medidas, para todas as voltas da sessão", () => {
  const m = (curva: number, d: number) => ({ curva, travagem_m: d, aceleracao_m: d + 100 });
  const t = trocosComuns([
    { valida: true, tempo_ms: 80_000, corner_metrics: [] }, // a de referência não tem medidas
    { valida: true, tempo_ms: 81_000, corner_metrics: [m(1, 200)] },
    { valida: true, tempo_ms: 82_000, corner_metrics: [m(1, 210), m(2, 600)] },
  ], 1000);
  assert.deepEqual(t, [{ curva: 1, w0: 160, w1: 410 }, { curva: 2, w0: 550, w1: 800 }]);
  assert.deepEqual(trocosComuns([], 1000), []);
});

/** Um quadrado de 400 de perímetro com um ponto a cada 25 (16 pontos) numa pista de 4000 m. */
const QUADRADO: Mapa = {
  pts: [[0, 0], [25, 0], [50, 0], [75, 0], [100, 0], [100, 25], [100, 50], [100, 75], [100, 100], [75, 100], [50, 100], [25, 100], [0, 100], [0, 75], [0, 50], [0, 25]],
  curvas: [[1, 100, 0], [2, 100, 100]],
};

test("mapa por distância: à escala da pista e acertado pelas curvas", () => {
  // Sem curvas medidas, a partir do primeiro ponto: 250 m entre pontos.
  assert.deepEqual(mapaPorDistancia(QUADRADO, 4000, new Map()).d.slice(0, 4), [0, 250, 500, 750]);
  // As curvas medem-se 60 m mais à frente do que no contorno (1000 e 2000 m): tudo anda 60 m.
  const m = mapaPorDistancia(QUADRADO, 4000, new Map([[1, 1060], [2, 2060]]));
  assert.deepEqual([m.d[0], m.d[4], m.d[15]], [60, 1060, 3810]);
  // 60 m mais atrás: o primeiro ponto fica no fim da volta e a lista roda, sempre a crescer.
  const n = mapaPorDistancia(QUADRADO, 4000, new Map([[1, 940], [2, 1940]]));
  assert.deepEqual([n.d[0], n.d[3], n.d[15]], [190, 940, 3940]);
  assert.ok(n.d.every((x, i) => i === 0 || x > n.d[i - 1]));
  assert.deepEqual(n.pts[3], m.pts[4]);
});

test("sem medidas na sessão: as curvas da volta ficam com o número do mapa só se baterem certo", () => {
  const s = volta(400, 500, 90); // mínima aos 450 m de 1000
  const mapa = (d: number): Mapa => ({ pts: QUADRADO.pts, curvas: [[7, ...(QUADRADO.pts[d] as [number, number])]] });
  // Pista de 1000 m: um ponto a cada 62,5 m; o 7.º ponto está aos 437,5 m.
  const certo = trocosDaVolta(s, 1000, mapa(7));
  assert.equal(certo.daSessao, true);
  assert.deepEqual(certo.trocos.map((t) => t.curva), [7]);
  const errado = trocosDaVolta(s, 1000, mapa(12));
  assert.equal(errado.daSessao, false);
  assert.deepEqual(errado.trocos.map((t) => t.curva), [1]);
  assert.equal(trocosDaVolta(s, 1000, null).daSessao, false);
});

test("os ficheiros batem certo com os tempos oficiais (100 ms de folga)", () => {
  assert.equal(bateCerto([0, 100, 500], 520), true);
  assert.equal(bateCerto([0, 100, 500], 700), false);
  assert.equal(bateCerto([0, 100, 500], null), true);
  // Cem pontos com os três últimos vazios: não há fim com que comparar.
  assert.equal(bateCerto([...Array(97).fill(0), null, null, null], 0), false);
});

const v = (numero: number, tempo_ms: number | null, valida = true, f: string | null = "laps/x"): VoltaDaLista =>
  ({ id: `v${numero}`, numero, tempo_ms, valida, ficheiro_storage: f });

test("o par que abre: a volta mais recente que não é a melhor, contra a melhor", () => {
  assert.deepEqual(parPorDefeito([v(1, 95_000), v(2, 93_000), v(3, 94_000), v(4, 93_500)]), { a: "v4", b: "v2" });
  assert.deepEqual(parPorDefeito([v(1, 95_000), v(2, 94_000), v(3, 93_000)]), { a: "v2", b: "v3" });
  // A última foi lenta (mais de 5 %: saída ou trânsito): abre a anterior.
  assert.deepEqual(parPorDefeito([v(1, 93_000), v(2, 94_000), v(3, 120_000)]), { a: "v2", b: "v1" });
  // Só há voltas lentas ou anuladas para lá da melhor.
  assert.deepEqual(parPorDefeito([v(1, 93_000), v(2, 120_000)]), { a: "v2", b: "v1" });
  assert.deepEqual(parPorDefeito([v(1, 93_000), v(2, 92_000, false)]), { a: "v2", b: "v1" });
  // A melhor sem telemetria não serve de comparação.
  assert.deepEqual(parPorDefeito([v(1, 92_000, true, null), v(2, 93_000), v(3, 94_000)]), { a: "v3", b: "v2" });
  assert.deepEqual(parPorDefeito([v(1, 93_000)]), { a: "v1", b: null });
  assert.deepEqual(parPorDefeito([v(1, 92_000, false)]), { a: "v1", b: null });
  assert.equal(parPorDefeito([v(1, 93_000, true, null)]), null);
});

test("só voltas válidas, com tempo e telemetria servem de comparação", () => {
  assert.deepEqual(servemDeComparacao([v(1, 94_000), v(2, 93_000, false), v(3, null), v(4, 93_500), v(5, 93_500), v(6, 90_000, true, null)]).map((x) => x.id), ["v4", "v5", "v1"]);
});

test("condição e pista: só o que é igual", () => {
  assert.deepEqual(condicaoCrua({ inicio: "Seco" }), { campo: "inicio", valor: "seco" });
  assert.deepEqual(condicaoCrua({ condicao: "chuva-fraca", inicio: "seco" }), { campo: "condicao", valor: "chuva-fraca" });
  assert.deepEqual(condicaoCrua({ condicao: "", inicio: "seco" }), { campo: "inicio", valor: "seco" });
  for (const x of [null, [], "seco", {}, { inicio: 3 }]) assert.equal(condicaoCrua(x), null);
  assert.equal(mesmaPista(5412, 5400), true);
  assert.equal(mesmaPista(5412, 5891), false);
});

test("médias por composto: só com o que foi medido", () => {
  const l = (composto: number | null, combustivel_kg: number | null, desgaste_pct: number | null) => ({ lap_id: "x", composto, combustivel_kg, desgaste_pct });
  assert.deepEqual(mediasPorComposto([l(16, 1.6, 2), l(16, 1.8, null), l(17, null, 1.5)]), [
    { composto: 16, voltas: 2, kg: 1.7000000000000002, pct: 2 },
    { composto: 17, voltas: 1, kg: null, pct: 1.5 },
  ]);
});

test("pedidos: ids validados", () => {
  const id = "0b8f5c1e-3a7d-4a51-9a53-0d6a3f1c2b4e";
  assert.equal(idDeVolta(id.toUpperCase()), id);
  assert.equal(idDeVolta("1; drop table laps"), null);
  assert.deepEqual(lerReferencia(`e:${id}`), { origem: "e", id });
  for (const x of [null, "", id, `x:${id}`, `s:${id}0`, `s:${id.slice(1)}`]) assert.equal(lerReferencia(x), null);
});

test("limite: 2 pedidos por segundo a cada piloto, e quanto falta para o seguinte", () => {
  let agora = 0;
  const espera = criarLimite(2, 1000, () => agora);
  assert.equal(espera("a"), 0);
  agora = 300;
  assert.deepEqual([espera("a"), espera("a"), espera("b")], [0, 700, 0]);
  agora = 1001;
  assert.deepEqual([espera("a"), espera("a")], [0, 299]);
});
