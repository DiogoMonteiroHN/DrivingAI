import { test } from "node:test";
import assert from "node:assert/strict";
import {
  amostrar, bateCerto, completa, condicaoCrua, criarLimite, curvasLadoALado, diferencaAcumulada, falhas, idDeVolta,
  lerReferencia, mapaPorDistancia, mediasPorComposto, medirLado, mesmaPista, numerosDaVolta, semCurva, parPorDefeito, passoDaGrelha,
  servemDeComparacao, tempoNoTroco, trocosComuns, trocosDasZonas, trocosDaVolta, trocosDoPar, type VoltaDaLista,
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

test("grelha: a 10 pacotes por segundo e 300 km/h as pontas também ficam preenchidas", () => {
  // Uma amostra a cada 8,3 m: a primeira aos 7 m e a última aos 992 m, a mais de um passo da meta.
  const ms = 3600 / 300;
  const s = Array.from({ length: 119 }, (_, i) => 7 + (i * 985) / 118).map((d) => am(d, d * ms, { kmh: 300 }));
  const { t } = amostrar(s, 1000, 5);
  assert.deepEqual([t[0], t[1], t[199], t[200]], [0, 60, 11_940, 12_000]);
  // O que passa dos metros feitos em 150 ms (12,5 m) já é um buraco.
  assert.equal(amostrar(s.filter((x) => x.d > 14), 1000, 5).t[0], null);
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
  assert.deepEqual(medirLado(a, troco), { pedal: "trava", travagemM: 400, semFundoM: 0, entradaKmh: 180, vminKmh: 88, saidaKmh: 180, aceleracaoM: 500, mudanca: 3, ms: 7000 });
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

test("curva a curva: um buraco de telemetria não dá medidas", () => {
  const troco = { curva: 8, w0: 350, w1: 600 };
  // A perder velocidade até ao meio da curva, como numa travagem a sério.
  const a = volta(400, 500, 90).map((x) => (x.d >= 400 && x.d < 450 ? { ...x, kmh: 140 - (x.d - 400) } : x));
  const com = (de: number, ate: number) => medirLado(a.filter((x) => x.d <= de || x.d >= ate), troco);
  const inteira = medirLado(a, troco);
  for (const m of [20, 34, 48]) {
    // A travagem (aos 400 m) calha no buraco: sabe-se que travou, mas não onde.
    const travagem = com(399 - m / 2, 399 + m / 2);
    assert.deepEqual([travagem.pedal, travagem.travagemM, travagem.vminKmh], ["trava", null, null], `${m} m`);
    // O ponto mais lento (aos 450 m): a travagem, antes dele, viu-se.
    const meio = com(450 - m / 2, 450 + m / 2);
    assert.deepEqual([meio.travagemM, meio.vminKmh, meio.mudanca], [400, null, null], `${m} m`);
    // Onde volta a fundo (aos 500 m) e à saída do troço (aos 600 m).
    assert.equal(com(499 - m / 2, 499 + m / 2).aceleracaoM, null, `${m} m`);
    assert.equal(com(600 - m / 2, 600 + m / 2).saidaKmh, null, `${m} m`);
    assert.equal(com(350 - m / 2, 350 + m / 2).entradaKmh, null, `${m} m`);
    // O tempo não depende das amostras do meio.
    assert.equal(meio.ms, inteira.ms);
  }
  // Sem travar, um buraco no troço também não deixa dizer que se foi a fundo.
  const reta = volta(2000, 2000, 180);
  assert.equal(medirLado(reta, troco).pedal, "fundo");
  assert.equal(medirLado(reta.filter((x) => x.d <= 430 || x.d >= 460), troco).pedal, null);
  // Com o jogo a 10 pacotes por segundo (uma amostra a cada 100 ms) mede-se tudo na mesma.
  let ultima = -Infinity;
  const rala = medirLado(a.filter((x) => x.t - ultima >= 100 && ((ultima = x.t), true)), troco);
  assert.ok([rala.travagemM, rala.vminKmh, rala.aceleracaoM, rala.entradaKmh, rala.saidaKmh].every((x) => x !== null));
});

test("curva a curva: quantos metros andou sem ir a fundo antes de travar", () => {
  const troco = { curva: 8, w0: 350, w1: 600 };
  const a = volta(400, 500, 90);
  const larga = (de: number) => a.map((x) => (x.d >= de && x.d < 400 ? { ...x, acel: 0 } : x));
  assert.deepEqual([medirLado(a, troco), medirLado(larga(330), troco)].map((x) => [x.travagemM, x.semFundoM]), [[400, 0], [400, 70]]);
  // Já vinha assim 100 m antes do troço: não se viu onde largou.
  assert.equal(medirLado(larga(200), troco).semFundoM, null);
});

/** Uma chicane medida como uma só curva: dois vértices (390 e 440 m), com os mesmos pedais. */
const chicane = (v1: number, v2: number, trava1: boolean, trava2: boolean): Amostra[] => {
  let t = 0;
  return Array.from({ length: 1001 }, (_, d) => {
    const [um, dois] = [d >= 300 && d < 398, d >= 416 && d < 490];
    const kmh = d === 390 ? v1 : d === 440 ? v2 : um || dois ? Math.max(v1, v2) + 5 : 180;
    const x = am(d, Math.round(t), { kmh, acel: um || dois ? 0.2 : 1, trav: (um && trava1 && d < 380) || (dois && trava2 && d < 435) ? 0.8 : 0 });
    t += 3600 / kmh;
    return x;
  });
};

test("chicane numa curva só: as duas voltas medem-se nos mesmos sítios", () => {
  const troco = { curva: 1, w0: 250, w1: 500 };
  // A mais lenta no segundo vértice, a outra no primeiro. Os pedais são iguais ao metro.
  for (const [x, y] of [[[84, 78], [82, 84]], [[76, 82], [83, 80]]] as const) {
    const [c] = curvasLadoALado(chicane(x[0], x[1], true, false), chicane(y[0], y[1], true, false), [troco]);
    assert.deepEqual([c.a.travagemM, c.a.aceleracaoM], [300, 490]);
    assert.deepEqual([c.b?.travagemM, c.b?.aceleracaoM], [300, 490]);
  }
  // Levantam na primeira e travam na segunda: as duas travaram, nos mesmos metros.
  const [c] = curvasLadoALado(chicane(152, 142, false, true), chicane(150, 151, false, true), [troco]);
  assert.deepEqual([c.a.pedal, c.a.travagemM, c.b?.pedal, c.b?.travagemM], ["trava", 416, "trava", 416]);
  // Com o mesmo vértice, cada medida continua a contar a partir dele.
  const [d] = curvasLadoALado(chicane(76, 82, true, false), chicane(78, 84, true, false), [troco]);
  assert.deepEqual([d.a.aceleracaoM, d.b?.aceleracaoM], [398, 398]);
});

type Metros = [de: number, ate: number];
/** 1000 m a 180 km/h (20 ms por metro). Não vai a fundo em `sem` (aí anda a 120 km/h) e trava em
 *  `travoes`; `lento`: o ponto mais lento. Com `buraco`, sem as amostras desses metros. */
const pedais = (sem: Metros[], travoes: Metros[], lento: number, buraco: Metros = [0, 0]): Amostra[] => {
  const em = (l: Metros[], d: number) => l.some(([de, ate]) => d >= de && d < ate);
  let t = 0;
  return Array.from({ length: 1001 }, (_, d) => {
    const kmh = d === lento ? 90 : em(sem, d) ? 120 : 180;
    const x = am(d, Math.round(t), { kmh, acel: em(sem, d) ? 0 : 1, trav: em(travoes, d) ? 0.9 : 0 });
    t += 3600 / kmh;
    return x;
  }).filter((x) => x.d <= buraco[0] || x.d >= buraco[1]);
};
const par = (a: Amostra[], b: Amostra[], w0: number, w1: number) => curvasLadoALado(a, b, [{ curva: 1, w0, w1 }])[0];

test("chicane: quem travou para o outro vértice não \"só levantou o pé\"", () => {
  // O troço (da travagem do 2.º vértice) começa aos 400 m. A outra travou dos 320 aos 395 para o 1.º
  // e dos 450 aos 470 para o 2.º; a escolhida travou uma vez, dos 310 aos 415.
  const c = par(pedais([[310, 520]], [[310, 415]], 415), pedais([[320, 490]], [[320, 395], [450, 470]], 470), 400, 650);
  assert.deepEqual([c.a.pedal, c.b?.pedal, c.a.travagemM, c.b?.travagemM], ["trava", "trava", null, null]);
  // Travou só antes do troço e entrou nele ainda sem acelerar: não se diz o que não se sabe.
  const so = medirLado(pedais([[320, 490]], [[320, 395]], 470), { curva: 1, w0: 400, w1: 650 });
  assert.deepEqual([so.pedal, so.travagemM], [null, null]);
  // Sem travão nenhum, levantou mesmo.
  assert.deepEqual(medirLado(pedais([[380, 490]], [], 470), { curva: 1, w0: 400, w1: 650 }).pedal, "levanta");
});

test("curva só do mapa: quem travou nesse pé levantado também não \"só levantou\"", () => {
  const t = { curva: 5, w0: 400, w1: 500, vertice: 440, pedais: [300, 560] as [number, number] };
  const m = (...x: Parameters<typeof pedais>) => {
    const { pedal, travagemM, continua } = medirLado(pedais(...x), t);
    // Sem pedal, fica dito que não foi a fundo: a curva não passa por reta.
    assert.equal(continua, pedal ? undefined : true);
    return [pedal, travagemM];
  };
  assert.deepEqual(m([[380, 450]], [], 440), ["levanta", 380]);
  // Travou dos 320 aos 380 m e chegou ao troço ainda sem acelerar; ou só tocou no travão.
  assert.deepEqual(m([[320, 450]], [[320, 380]], 440), [null, null]);
  assert.deepEqual(m([[410, 430]], [[415, 418]], 440), [null, null]);
  // Num buraco antes do troço, dentro do mesmo pé levantado, cabia uma travagem.
  assert.deepEqual(m([[320, 450]], [], 440, [330, 370]), [null, null]);
  // Travar já para a curva seguinte não muda o que se fez nesta.
  assert.deepEqual(m([[420, 450], [520, 700]], [[530, 600]], 440), ["levanta", 420]);
});

test("chicane: travagens de vértices diferentes não se comparam", () => {
  // As duas são mais lentas no 2.º vértice. A outra trava aos 320 m e outra vez aos 450; a escolhida
  // uma só vez, aos 332: travou 12 m mais tarde, não 118 m mais cedo.
  const outra = pedais([[320, 490]], [[320, 395], [450, 470]], 470);
  const c = par(pedais([[332, 520]], [[332, 460]], 462), outra, 400, 650);
  assert.deepEqual([c.a.pedal, c.a.travagemM, c.a.semFundoM], ["trava", null, null]);
  assert.deepEqual([c.b?.pedal, c.b?.travagemM, c.b?.semFundoM], ["trava", null, null]);
  // A travar as duas só para o 2.º, comparam-se.
  const d = par(pedais([[320, 490]], [[440, 470]], 470), pedais([[320, 490]], [[450, 470]], 470), 400, 650);
  assert.deepEqual([d.a.travagemM, d.b?.travagemM], [440, 450]);
});

test("chicane: o acelerador compara-se onde as duas vão a fundo", () => {
  // A escolhida ainda vai a fundo entre os vértices (398 a 416 m) e a outra não.
  const c = par(pedais([[300, 398], [416, 490]], [[300, 380]], 390), pedais([[300, 505]], [[300, 380]], 390), 250, 600);
  assert.deepEqual([c.a.aceleracaoM, c.b?.aceleracaoM], [490, 505]);
  assert.deepEqual([c.a.travagemM, c.b?.travagemM], [300, 300]);
});

test("curva simples: quem é mais lento muito mais à frente não perde medidas", () => {
  // Passa do ponto: trava 15 m mais tarde, é mais lento 37 m depois e só vai a fundo 58 m depois.
  const c = par(pedais([[415, 580]], [[415, 500]], 527), pedais([[400, 522]], [[400, 470]], 490), 350, 650);
  assert.deepEqual([c.a.travagemM, c.a.aceleracaoM, c.b?.travagemM, c.b?.aceleracaoM], [415, 580, 400, 522]);
  // Trava já depois do ponto mais lento da outra, que só levantou o pé.
  const d = par(pedais([[488, 590]], [[488, 530]], 530), pedais([[400, 511]], [], 485), 350, 650);
  assert.deepEqual([d.a.pedal, d.a.travagemM, d.a.aceleracaoM], ["trava", 488, 590]);
  assert.deepEqual([d.b?.pedal, d.b?.travagemM, d.b?.aceleracaoM], ["levanta", 400, 511]);
});

/** A mesma volta com uma amostra a cada `ms` (17: 60 por segundo; 50: 20 por segundo). */
const aCada = (s: Amostra[], ms: number): Amostra[] => {
  let ultima = -Infinity;
  return s.filter((x) => x.t - ultima >= ms && ((ultima = x.t), true));
};

test("acelerador: um descuido de um instante não muda o ponto a fundo", () => {
  const troco = { curva: 1, w0: 350, w1: 650 };
  const aos = (ponto: number) => pedais([[400, ponto]], [[400, 450]], 460);
  // A outra vai a fundo desde os 505 m e alivia 3 m para 86 %, em vários sítios até a escolhida lá chegar (570).
  for (const onde of [515, 530, 543, 558, 563]) {
    const outra = aos(505).map((x) => (x.d >= onde && x.d < onde + 3 ? { ...x, acel: 0.86 } : x));
    for (const ms of [17, 50]) {
      const [a, b] = [aCada(aos(570), ms), aCada(outra, ms)];
      const limpa = medirLado(aCada(aos(505), ms), troco).aceleracaoM as number;
      assert.ok(limpa >= 505 && limpa <= 508);
      assert.equal(medirLado(b, troco).aceleracaoM, limpa, `aos ${onde} m, uma amostra a cada ${ms} ms`);
      const c = par(a, b, 350, 650);
      assert.deepEqual([c.a.aceleracaoM, c.b?.aceleracaoM], [medirLado(a, troco).aceleracaoM, limpa]);
    }
  }
});

test("curva simples: quem foi a fundo cedo de mais e levantou não \"acelera mais tarde\"", () => {
  // A escolhida vai a fundo dos 505 aos 535 m, levanta e volta aos 565; a outra só lá chega aos 545.
  const cedo = pedais([[400, 505], [535, 565]], [[400, 450]], 460);
  const outra = (ponto: number) => pedais([[400, ponto]], [[400, 450]], 460);
  for (const c of [par(cedo, outra(545), 350, 650), par(outra(545), cedo, 350, 650)]) {
    assert.deepEqual([c.a.aceleracaoM, c.b?.aceleracaoM], [null, null]);
    // A travagem mediu-se na mesma.
    assert.deepEqual([c.a.travagemM, c.b?.travagemM], [400, 400]);
  }
  // Se a outra já ia a fundo antes dela, é mesmo mais tarde.
  const d = par(outra(565), outra(545), 350, 650);
  assert.deepEqual([d.a.aceleracaoM, d.b?.aceleracaoM], [565, 545]);
});

test("um toque colado à travagem, ou ao \"a fundo\", não é onde começa", () => {
  const troco = { curva: 1, w0: 350, w1: 650 };
  const m = (...travoes: Metros[]) => {
    const { pedal, travagemM, semFundoM } = medirLado(pedais([[400, 500]], travoes, 460), troco);
    return [pedal, travagemM, semFundoM];
  };
  // 3 m (60 ms) a menos de 20 m da travagem: tanto pode ser já ela como não ser nada, por isso não se diz.
  assert.deepEqual(m([385, 388], [400, 450]), ["trava", null, null]);
  // Longe dela não conta.
  assert.deepEqual(m([360, 363], [400, 450]), ["trava", 400, 0]);
  // E 6 m (120 ms) já é travar.
  assert.deepEqual(m([385, 391], [400, 450]), ["trava", 385, 0]);
  // O mesmo no acelerador: 3 m a fundo e 10 m sem ele antes de lá ficar.
  const toque = (de: number) => medirLado(pedais([[400, de], [de + 3, 500]], [[400, 450]], 460), troco).aceleracaoM;
  assert.deepEqual([toque(487), toque(470)], [null, 500]);
});

test("curva a curva: o que pode estar escondido num buraco não se diz", () => {
  const troco = { curva: 1, w0: 350, w1: 650 };
  const m = (...x: Parameters<typeof pedais>) => {
    const { travagemM, semFundoM, aceleracaoM } = medirLado(pedais(...x), troco);
    return [travagemM, semFundoM, aceleracaoM];
  };
  // Levanta aos 330, volta a fundo aos 350, levanta aos 370 e trava aos 400: 30 m, não 70.
  const pe: Parameters<typeof pedais> = [[[330, 350], [370, 500]], [[400, 450]], 460];
  assert.deepEqual(m(...pe), [400, 30, 500]);
  assert.equal(m(...pe, [345, 375])[1], null);
  // A fundo aos 500 e outro levantar dos 515 aos 560: o segundo "a fundo" não é onde voltou a ele.
  const fundo: Parameters<typeof pedais> = [[[400, 500], [515, 560]], [[400, 450]], 460];
  assert.deepEqual(m(...fundo), [400, 0, 500]);
  assert.deepEqual(m(...fundo, [495, 525]), [400, 0, null]);
  // Uma travagem dos 370 aos 380 no buraco: a dos 420 não é de certeza a primeira.
  const trava: Parameters<typeof pedais> = [[[370, 390], [420, 500]], [[370, 380], [420, 450]], 460];
  assert.deepEqual(m(...trava, [365, 395]), [null, null, 500]);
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

test("números oficiais: todas as curvas do circuito, sem cortar as medidas nem repetir metros", () => {
  // Sakhir (5412 m): as travagens de 24/12 e as posições oficiais; o acelerador a fundo é inventado.
  const medidas: Record<number, [number, number]> = {
    1: [584, 850], 4: [1403, 1620], 6: [1826, 1960], 8: [2161, 2360], 10: [2678, 2860], 11: [3346, 3560], 13: [4001, 4200], 14: [4793, 4992],
  };
  const oficiais = [726, 829, 940, 1526, 1795, 1892, 2014, 2263, 2634, 2733, 3460, 3835, 4130, 4923, 5008];
  const t = trocosDasZonas(oficiais.map((v, i) => (medidas[i + 1]
    ? { n: i + 1, de: medidas[i + 1][0], ate: medidas[i + 1][1] } : { n: i + 1, de: v - 50, ate: v + 100, vertice: v })), 5412);
  // A 2 faz-se antes de a 1 voltar a fundo; a 15, a 16 m de a 14 lá chegar.
  assert.deepEqual(t.flatMap((x) => (x.com ? [[x.curva, ...x.com.map((c) => c.curva)]] : [])), [[1, 2], [14, 15]]);
  assert.deepEqual(t.map((x) => x.curva), [1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]);
  for (const [i, x] of t.entries()) {
    assert.ok(i === 0 || x.w0 >= t[i - 1].w1, `a ${x.curva} começa antes de acabar a anterior`);
    if (x.vertice === undefined) assert.ok(x.w0 <= medidas[x.curva][0] && x.w1 >= medidas[x.curva][1], `cortou a ${x.curva}`);
    else assert.ok(x.w0 <= x.vertice - 10 && x.w1 >= x.vertice + 10, `sem lugar para a ${x.curva}`);
  }
  // Longe das outras: 50 m antes e 100 m depois do meio, e os pedais desde 100 m antes.
  assert.deepEqual(t.find((x) => x.curva === 12), { curva: 12, w0: 3785, w1: 3935, vertice: 3835, pedais: [3685, 3935] });
  // Encostada à 6: o troço da 5 acaba 10 m depois do meio dela, e a 6 procura a travagem onde sempre.
  assert.deepEqual([t[3].w1, t[4].w0, t[4].pedais], [1805, 1805, [1676, 2060]]);
  assert.deepEqual(trocosDasZonas([], 5412), []);
});

test("curva só no mapa: a fundo, a levantar o pé, ou a travagem da curva seguinte", () => {
  const troco = { curva: 12, w0: 350, w1: 500, vertice: 400, pedais: [250, 500] as [number, number] };
  const m = (s: Amostra[]) => {
    const x = medirLado(s, troco);
    return [x.pedal, x.travagemM, x.aceleracaoM, x.ms];
  };
  const reta = volta(2000, 2000, 180);
  assert.deepEqual(m(reta), ["fundo", null, null, 3000]);
  assert.deepEqual(m(reta.map((x) => (x.d >= 380 && x.d < 420 ? { ...x, acel: 0.5 } : x))), ["levanta", 380, 420, 3000]);
  // Já a travar para a curva a seguir, ou ainda a sair da anterior: não é desta.
  assert.deepEqual(m(reta.map((x) => (x.d >= 480 ? { ...x, acel: 0, trav: 0.9 } : x))).slice(0, 3), [null, null, null]);
  assert.deepEqual(m(reta.map((x) => (x.d < 360 ? { ...x, acel: 0.6 } : x))).slice(0, 3), [null, null, null]);
  // Levanta o pé ali e só volta a fundo depois do troço: pode ser já para a seguinte, mas largou.
  const longo = medirLado(reta.map((x) => (x.d >= 380 && x.d < 520 ? { ...x, acel: 0.5 } : x)), troco);
  assert.deepEqual([longo.pedal, longo.continua, medirLado(reta, troco).continua], [null, true, undefined]);
  // O número e o cursor ficam no meio da curva, não no ponto mais lento do troço.
  const [c] = curvasLadoALado(volta(480, 600, 90), null, [troco]);
  assert.deepEqual([c.apice, c.soNoMapa], [400, true]);
});

test("curva medida com outra logo a seguir: o acelerador a fundo pode vir já no troço dela", () => {
  const a = volta(400, 500, 90);
  assert.equal(medirLado(a, { curva: 1, w0: 350, w1: 480 }).aceleracaoM, null);
  const m = medirLado(a, { curva: 1, w0: 350, w1: 480, pedais: [250, 580] });
  assert.deepEqual([m.travagemM, m.aceleracaoM, m.ms], [400, 500, 5000 - 20 * 50 + 80 * 40 - 4000 + 1000]);
});

test("par: com números oficiais entram todas as curvas; sem eles fica tudo como estava", () => {
  // Ida e volta em 1000 m, com um ponto a cada 10: a 1 (450 m) medida e a 2 (800 m) só no mapa.
  const mapa: Mapa = { pts: Array.from({ length: 100 }, (_, i) => (i < 50 ? [i * 10, 0] : [990 - i * 10, 10])), curvas: [[1, 450, 0], [2, 190, 10]] };
  const s = volta(400, 500, 90);
  const comMedidas = [
    { numero: 1, valida: true, tempo_ms: 80_000, mapa, corner_metrics: [] },
    { numero: 2, valida: true, tempo_ms: 81_000, mapa: null, corner_metrics: [{ curva: 1, travagem_m: 400, aceleracao_m: 500 }] },
  ];
  const antiga = trocosDoPar(comMedidas, s, 1000, false);
  assert.deepEqual(antiga, { trocos: trocosComuns(comMedidas, 1000), daSessao: true });
  const oficial = trocosDoPar(comMedidas, s, 1000, true);
  assert.equal(oficial.daSessao, true);
  assert.deepEqual(oficial.trocos.map(({ curva, w0, w1, vertice }) => [curva, w0, w1, vertice]), [[1, 350, 600, undefined], [2, 750, 900, 800]]);
  // Só a volta de referência, sem medidas: as desta volta, com os números do mapa.
  const so = trocosDoPar(comMedidas.slice(0, 1), s, 1000, true);
  assert.deepEqual([so.daSessao, so.trocos.map((t) => t.curva)], [true, [1, 2]]);
  assert.deepEqual([so.trocos[0].w0, so.trocos[0].w1], [350, 600]);
  // Sem mapa não há de onde tirar números: contam-se 1, 2, 3…
  assert.equal(trocosDoPar([{ ...comMedidas[0], mapa: null }], s, 1000, true).daSessao, false);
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
  // Um rival da mesma volta: o carro (0 a 23) e a volta dele.
  assert.deepEqual(lerReferencia("r:6-12"), { origem: "r", id: "6-12" });
  for (const x of ["r:", "r:6", "r:24-1", "r:6-256", "r:6-1-2", "r:-1-2", `r:${id}`]) assert.equal(lerReferencia(x), null);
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
