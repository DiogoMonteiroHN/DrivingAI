import assert from "node:assert/strict";
import { test } from "node:test";
import {
  contextoSessao, conversaParaModelo, instrucoes, limparTexto, type Mensagem, notaDaVoz, type SessaoDebrief, validarResposta,
} from "./debrief.ts";
import { ondeAnulada, zonasDaSessao } from "./anulada.ts";
import type { CurvaMedida } from "./curva-ganhar.ts";
import { grelhaMicrosetores } from "./microsetores.ts";

const volta = (numero: number, tempo_ms: number | null, valida = true, micro: number[] | null = null, curvas: SessaoDebrief["laps"][0]["corner_metrics"] = []) => ({
  numero, tempo_ms, valida, s1_ms: null, s2_ms: null, s3_ms: null, microsetores_ms: micro, corner_metrics: curvas,
});

const sessao: SessaoDebrief = {
  jogo: "f1-25", pista: "10", carro: "mclaren", tipo_sessao: "treino",
  condicoes: { inicio: "seco", lixo: [1, 2], fundo: { a: { b: { c: 1 } } } },
  created_at: "2026-12-20T10:00:00Z",
  laps: [
    volta(2, 106_000, true, [50_000, 56_000], [
      { curva: 1, travagem_m: 105, vmin_kmh: 82, aceleracao_m: 40, delta_ms: 0 },
      { curva: 6, travagem_m: 90, vmin_kmh: 140, aceleracao_m: 20, delta_ms: 0 },
    ]),
    volta(1, 107_500, true, [49_500, 58_000], [
      { curva: 1, travagem_m: 120, vmin_kmh: 80, aceleracao_m: 45, delta_ms: -100 },
      { curva: 6, travagem_m: 85, vmin_kmh: 130, aceleracao_m: 30, delta_ms: 400 },
    ]),
    volta(3, 104_000, false),
  ],
};

test("contexto: só o medido, melhor volta, ideal e curvas", () => {
  const c = contextoSessao(sessao, "Spa-Francorchamps", [{ tipo: "setup", texto: "Menos asa", created_at: "2026-12-19T09:00:00Z" }], grelhaMicrosetores((sessao).laps));
  assert.match(c, /Track: Spa-Francorchamps/);
  assert.match(c, /Laps: 3 in total, 2 valid/);
  // A volta 3 (inválida, mais rápida) não é a melhor.
  assert.match(c, /Best valid lap: lap 2, 1:46\.000/);
  // Ideal = 49,5 + 56,0.
  assert.match(c, /Ideal lap \(sum of best 2 microsectors over 2 valid laps\): 1:45\.500/);
  assert.match(c, /3 \| 1:44\.000 \| no \| — \| — \| —/);
  // T6: mediana de 0 e 400 = 200; medidas da melhor volta (2).
  assert.match(c, /T6 \| 200 \| 90 \| 140 \| 20/);
  assert.match(c, /inicio=seco/);
  assert.doesNotMatch(c, /lixo/);
  assert.match(c, /2026-12-19 \[setup\] Menos asa/);
});

test("contexto com mais de 200 voltas: as contas são de todas, só a lista é que não", () => {
  const laps = Array.from({ length: 240 }, (_, i) => volta(i + 1, i === 9 ? 100_000 : 105_000));
  const c = contextoSessao({ ...sessao, laps }, "Spa", [], null);
  assert.match(c, /Laps: 240 in total, 240 valid/);
  assert.match(c, /Best valid lap: lap 10, 1:40\.000/);
  assert.match(c, /\(only the last 200 of the 240 laps are listed;/);
  assert.equal(c.match(/^\d+ \| 1:4/gm)?.length, 200);
  assert.match(c, /^240 \| /m);
  assert.doesNotMatch(contextoSessao(sessao, "Spa", [], null), /are listed/);
});

test("números das curvas: oficiais só nas sessões que o dizem", () => {
  const g = grelhaMicrosetores(sessao.laps);
  const daApp = contextoSessao(sessao, "Spa", [], g);
  assert.match(daApp, /count the corners the app found on this track, in order: they may differ/);
  assert.doesNotMatch(daApp, /are the circuit's official numbers/);
  const oficial = contextoSessao({ ...sessao, condicoes: { inicio: "seco", curvas: "oficiais" } }, "Spa", [], g);
  assert.match(oficial, /Turn numbers are the circuit's official numbers\./);
  assert.doesNotMatch(oficial, /the app found on this track/);
  // O sinal não é uma condição da pista.
  assert.match(oficial, /Conditions: inicio=seco\./);
});

test("decisões de sessões com outra numeração vão marcadas, nos dois sentidos", () => {
  const g = grelhaMicrosetores(sessao.laps);
  const antiga = { tipo: "treino", texto: "Travar mais tarde na curva 2", created_at: "2026-12-20T09:00:00Z", condicoes: { inicio: "seco" } };
  const nova = { tipo: "treino", texto: "Travar mais tarde na curva 4", created_at: "2026-12-23T09:00:00Z", condicoes: { inicio: "seco", curvas: "oficiais" } };
  const oficial = contextoSessao({ ...sessao, condicoes: { curvas: "oficiais" } }, "Spa", [nova, antiga], g);
  assert.match(oficial, /2026-12-23 \[treino\] Travar mais tarde na curva 4/);
  assert.match(oficial, /2026-12-20 \[treino\] \[other turn numbers\] Travar mais tarde na curva 2/);
  assert.match(oficial, /NOT the same turn as in this session/);
  const daApp = contextoSessao(sessao, "Spa", [nova, antiga], g);
  assert.match(daApp, /2026-12-23 \[treino\] \[other turn numbers\]/);
  assert.match(daApp, /2026-12-20 \[treino\] Travar/);
  // Tudo com a mesma numeração: sem aviso.
  assert.doesNotMatch(contextoSessao(sessao, "Spa", [antiga], g), /other turn numbers/);
});

test("contexto: o engenheiro sabe a categoria do carro (F1 ou F2)", () => {
  const carro = (c: string, jogo = "f1-25", condicoes: unknown = { inicio: "seco" }) =>
    /Car: ([^.]*)\./.exec(contextoSessao({ ...sessao, jogo, carro: c, condicoes }, "Sakhir", [], null))?.[1];
  assert.equal(carro("f2"), "F2");
  assert.equal(carro("f1", "f1-25", { inicio: "seco", curvas: "oficiais" }), "F1 2026");
  assert.equal(carro("carro:132", "iracing"), "carro:132");
  assert.equal(carro("carro:?"), "Unknown car");
  // Até à app 0.2.1, a F2 também ficava como "f1".
  assert.equal(carro("f1"), "F1 25 car, category not recorded (F1 2026, F1 2025 or F2)");
});

test("ideal: a contagem de microssetores mais comum, como a grelha da página", () => {
  const laps = [
    volta(1, 100_000, true, [100_000]),
    volta(2, 101_000, true, [50_000, 51_000]),
    volta(3, 100_800, true, [50_800, 50_000]),
  ];
  const c = contextoSessao({ ...sessao, laps }, "Spa", [], grelhaMicrosetores(({ ...sessao, laps }).laps));
  assert.match(c, /Ideal lap \(sum of best 2 microsectors over 2 valid laps\): 1:40\.000/);
  assert.match(c, /Best valid lap: lap 1, 1:40\.000/);
});

test("contexto sem voltas nem curvas não inventa nada", () => {
  const c = contextoSessao({ ...sessao, laps: [] }, "Spa", [], grelhaMicrosetores(({ ...sessao, laps: [] }).laps));
  assert.match(c, /Laps: 0 in total, 0 valid/);
  assert.doesNotMatch(c, /Best valid lap|Ideal lap/);
  assert.match(c, /no per-corner measurements/);
});

test("volta inválida com curvas: diz onde se estragou, sem ideal de uma só volta", () => {
  // A forma da primeira sessão real (Sakhir, contrarrelógio): só a volta inválida tinha curvas.
  const laps = [
    volta(1, 105_645),
    volta(2, 104_420, true, [50_000, 54_420]),
    volta(3, 116_345, false, [61_000, 55_345], [
      { curva: 1, travagem_m: 583.996, vmin_kmh: 74, aceleracao_m: 781.247, delta_ms: 139 },
      { curva: 3, travagem_m: 1825.52, vmin_kmh: 151, aceleracao_m: 2034.73, delta_ms: -20 },
      { curva: 4, travagem_m: 2161.28, vmin_kmh: 24, aceleracao_m: 2345.32, delta_ms: 10_999 },
    ]),
  ];
  const c = contextoSessao({ ...sessao, laps }, "Sakhir", [], grelhaMicrosetores(laps));
  assert.match(c, /in the valid laps yet/);
  // A T3 é a melhor das medidas (−20 ms), mesmo abaixo dos 100 ms.
  assert.match(c, /^3 \| T4 \+10999 ms, min 24 km\/h; T1 \+139 ms, min 74 km\/h \| T3 -20 ms, min 151 km\/h$/m);
  assert.doesNotMatch(c, /Ideal lap/);
  // Falta a T2: diz que pode faltar uma curva, e que pode ser a da saída de pista.
  assert.match(c, /A turn may be missing because it was not measured, and it can be the one where the driver went off/);
  assert.match(c, /official numbers/);
});

test("volta anulada: diz ao engenheiro onde, sem inventar o motivo nem o sítio", () => {
  // Os tempos do teste real no F1 (Sakhir, contrarrelógio): só a volta 3 contou.
  const curvas = [
    { curva: 1, travagem_m: 580, vmin_kmh: 74, aceleracao_m: 780, delta_ms: null },
    { curva: 4, travagem_m: 1800, vmin_kmh: 151, aceleracao_m: 2030, delta_ms: null },
  ];
  const laps = [
    { ...volta(1, 94_853, false, null, curvas), anulada_m: 2075.4 },
    { ...volta(2, 98_552, false, null, curvas), anulada_m: 0 },
    volta(3, 95_306, true, null, curvas),
    { ...volta(4, 93_739, false, null, curvas), anulada_m: 1200 },
    { ...volta(5, 92_699, false, null, curvas), anulada_m: null },
  ];
  const c = contextoSessao({ ...sessao, laps }, "Sakhir", [], grelhaMicrosetores(laps));
  assert.match(c, /\n1 \| around T4, 2075 m from the start line/);
  assert.match(c, /\n2 \| already invalid when it started/);
  assert.match(c, /\n4 \| not near a known corner, 1200 m from the start line/);
  assert.match(c, /Other invalid laps: where the game invalidated them is not known/);
  assert.match(c, /The game does not say why/);
  // A melhor volta foi a referência: as medidas dela estão lá, sem uma diferença inventada.
  assert.match(c, /T4 \| — \| 1800 \| 151 \| 2030/);
  // Voltas de antes desta coluna: diz que não se sabe.
  const antigas = contextoSessao({ ...sessao, laps: [volta(1, 94_853, false)] }, "Sakhir", [], null);
  assert.match(antigas, /Invalid laps: where the game invalidated them is not known/);
  assert.doesNotMatch(antigas, /The game does not say why/);
  // Sem voltas inválidas não se fala disso.
  assert.doesNotMatch(contextoSessao({ ...sessao, laps: [volta(1, 94_853)] }, "Sakhir", [], null), /invalidated/);
});

test("voltas anuladas: diz onde se ganhou, quantas curvas se mediram e o que é a referência", () => {
  // Deltas (voltas 4 e 5) e mínimas (volta 5) de uma sessão real; os tempos são de exemplo.
  const curvas = (deltas: number[], minimas: number[] = []) => deltas.map((delta_ms, i) => ({
    curva: i + 1, travagem_m: null, vmin_kmh: minimas[i] ?? null, aceleracao_m: null, delta_ms,
  }));
  const laps = [
    volta(3, 100_000),
    volta(4, 99_000, false, null, curvas([26, -78, 271, -340, -1232, -130, 370, -260])),
    volta(5, 98_000, false, null, curvas([-254, -60, 42, -699, -1065, -158, 37, -205], [65, 108, 188, 76, 74, 155, 144, 119])),
  ];
  const c = contextoSessao({ ...sessao, laps }, "Spa", [], grelhaMicrosetores(laps));
  // As perdas como antes e, agora, os 3 maiores ganhos (do maior para o menor).
  assert.match(c, /^4 \| T7 \+370 ms, min — km\/h; T3 \+271 ms, min — km\/h \| T5 -1232 ms, min — km\/h; T4 -340 ms, min — km\/h; T8 -260 ms, min — km\/h$/m);
  // Sem perdas de 100 ms ou mais, a volta 5 desaparecia; agora fica com a pior e os ganhos.
  assert.match(c, /^5 \| T3 \+42 ms, min 188 km\/h \| T5 -1065 ms, min 74 km\/h; T4 -699 ms, min 76 km\/h; T1 -254 ms, min 65 km\/h$/m);
  // Lista de voltas: as 8 curvas medidas de cada uma, e a mais rápida mesmo anulada.
  assert.match(c, /^3 \| 1:40\.000 \| yes \| — \| — \| — \| 0$/m);
  assert.match(c, /^4 \| 1:39\.000 \| no \| — \| — \| — \| 8$/m);
  assert.match(c, /^5 \| 1:38\.000 \| no \| — \| — \| — \| 8$/m);
  assert.match(c, /Best valid lap: lap 3, 1:40\.000/);
  assert.match(c, /Reference lap: for each lap, the best valid complete lap driven before it/);
  assert.match(c, /- = time gained/);
});

const comDeltas = (...deltas: (number | null)[]) => deltas.map((delta_ms, i) => ({
  curva: i + 1, travagem_m: null, vmin_kmh: 90, aceleracao_m: null, delta_ms,
}));

test("voltas anuladas: a pior e a melhor curva vão sempre; as outras só com 100 ms ou mais", () => {
  const laps = [
    volta(3, 100_000),
    // Nenhuma chega aos 100 ms: a volta desaparecia, com 8 curvas medidas na lista.
    volta(4, 100_100, false, null, comDeltas(20, -90, 95, 30, -40, 10, 20, -10)),
    // Só perdas: a melhor é a que menos perdeu (T4), não a última da lista das piores.
    volta(5, 103_000, false, null, comDeltas(400, 300, 200, 5, 100)),
    volta(6, 101_000, false, null, comDeltas(100, 99, -99, -100)),
  ];
  const c = contextoSessao({ ...sessao, laps }, "Spa", [], grelhaMicrosetores(laps));
  assert.match(c, /^4 \| T3 \+95 ms, min 90 km\/h \| T2 -90 ms, min 90 km\/h$/m);
  assert.match(c, /^5 \| T1 \+400 ms, min 90 km\/h; T2 \+300 ms, min 90 km\/h; T3 \+200 ms, min 90 km\/h \| T4 \+5 ms, min 90 km\/h$/m);
  assert.match(c, /^6 \| T1 \+100 ms, min 90 km\/h \| T4 -100 ms, min 90 km\/h$/m);
  assert.match(c, /Last 3 of 3 invalid laps with measured turns/);
});

test("voltas anuladas: no máximo as últimas 10, e diz quantas ficaram de fora", () => {
  const laps = [
    ...Array.from({ length: 12 }, (_, i) => volta(i + 1, 100_000, false, null, comDeltas(150, -120))),
    volta(13, 100_000, false, null, comDeltas(null)),
  ];
  const c = contextoSessao({ ...sessao, laps }, "Spa", [], grelhaMicrosetores(laps));
  assert.deepEqual(c.match(/^\d+(?= \| T1 \+150 ms)/gm), ["3", "4", "5", "6", "7", "8", "9", "10", "11", "12"]);
  assert.match(c, /Last 10 of 12 invalid laps with measured turns/);
  // Curva sem delta não conta como medida face à referência.
  assert.match(c, /^13 \| 1:40\.000 \| no \| — \| — \| — \| 0$/m);
  assert.doesNotMatch(c, /T1 —/);
});

test("volta válida sem tempo oficial: as curvas medidas entram nas medianas", () => {
  const laps = [volta(3, 100_000), volta(4, null, true, null, comDeltas(-500, 300, 20))];
  const c = contextoSessao({ ...sessao, laps }, "Spa", [], grelhaMicrosetores(laps));
  assert.match(c, /Laps: 2 in total, 1 valid with an official time/);
  assert.match(c, /^4 \| — \| yes \| — \| — \| — \| 3$/m);
  assert.match(c, /^T1 \| -500 \| — \| — \| —$/m);
  assert.match(c, /^T2 \| 300 \| /m);
  assert.doesNotMatch(c, /no per-corner measurements/);
});

test("volta anulada com curvas e sítio: ganhos, sítio e motivo ditos uma só vez, sem se contradizerem", () => {
  const curvas = [
    { curva: 1, travagem_m: 580, vmin_kmh: 74, aceleracao_m: 780, delta_ms: 139 },
    { curva: 4, travagem_m: 1800, vmin_kmh: 151, aceleracao_m: 2030, delta_ms: -300 },
  ];
  const referencia = volta(2, 95_306, true, null, curvas.map((c) => ({ ...c, delta_ms: null })));
  const ler = (...anuladas: (number | null)[]) => contextoSessao({
    ...sessao, condicoes: { curvas: "oficiais" },
    laps: [referencia, ...anuladas.map((anulada_m, i) => ({ ...volta(i + 3, 94_000, false, null, curvas), anulada_m }))],
  }, "Sakhir", [], null);
  const vezes = (c: string, re: RegExp) => (c.match(re) ?? []).length;
  const c = ler(2075, null);
  assert.match(c, /^3 \| T1 \+139 ms, min 74 km\/h \| T4 -300 ms, min 151 km\/h$/m);
  assert.match(c, /^3 \| around T4, 2075 m from the start line$/m);
  assert.match(c, /Other invalid laps: where the game invalidated them is not known\./);
  assert.equal(vezes(c, /\bwhy\b/g), 1);
  assert.equal(vezes(c, /circuit's official numbers/g), 1);
  // Sem o sítio de nenhuma: também uma só vez.
  assert.equal(vezes(ler(null, null), /\bwhy\b/g), 1);
  // A primeira referência tem medidas mas não diferenças: não conta como comparada.
  assert.match(c, /^2 \| 1:35\.306 \| yes \| — \| — \| — \| 0$/m);
  assert.match(c, /the first reference lap has no deltas/);
});

test("o debrief diz a mesma curva que a tabela da página para cada volta anulada", () => {
  // 5,4 km a direito, um ponto a cada 10 m; a 14 está medida e a 15 só no mapa.
  const mapa = { pts: Array.from({ length: 541 }, (_, i) => [i * 10, 0]), curvas: [[1, 680, 0], [14, 4850, 0], [15, 5030, 0]] };
  const curvas = [
    { curva: 1, travagem_m: 580, vmin_kmh: 74, aceleracao_m: 780, delta_ms: 139 },
    { curva: 14, travagem_m: 4760, vmin_kmh: 120, aceleracao_m: 4960, delta_ms: -300 },
  ];
  const laps = [
    { ...volta(2, 95_306, true, null, curvas), mapa },
    ...[5012.4, 4900, 690, 2500, 0].map((anulada_m, i) => ({ ...volta(i + 3, 96_000, false, null, curvas), anulada_m, mapa: null })),
  ];
  const c = contextoSessao({ ...sessao, condicoes: { curvas: "oficiais" }, laps }, "Sakhir", [], null);
  // O que a tabela da página diz.
  const zonas = zonasDaSessao(laps);
  assert.deepEqual(laps.slice(1).map((v) => ondeAnulada("anulada_m" in v ? v.anulada_m : null, zonas)), [
    { tipo: "curva", n: 15 }, { tipo: "curva", n: 14 }, { tipo: "curva", n: 1 }, { tipo: "km", m: 2500 }, { tipo: "inicio" },
  ]);
  assert.match(c, /^3 \| around T15, 5012 m from the start line$/m);
  assert.match(c, /^4 \| around T14, 4900 m/m);
  assert.match(c, /^5 \| around T1, 690 m/m);
  assert.match(c, /^6 \| not near a known corner, 2500 m/m);
  assert.match(c, /^7 \| already invalid when it started/m);
  // A 15 não foi medida: pode dizer-se que foi lá, sem falar do tempo nem da condução.
  assert.doesNotMatch(c, /^T15 \|/m);
  assert.match(c, /say nothing about the time or the driving there, only that a lap was invalidated around one of them/);
});

test("ganhos, números oficiais, sítio da anulação e categoria do carro: tudo no mesmo contexto, uma vez", () => {
  const curvas = [
    { curva: 1, travagem_m: 580, vmin_kmh: 74, aceleracao_m: 780, delta_ms: 139 },
    { curva: 4, travagem_m: 1800, vmin_kmh: 151, aceleracao_m: 2030, delta_ms: -300 },
  ];
  const c = contextoSessao({
    ...sessao, jogo: "f1-25", carro: "f2", condicoes: { inicio: "seco", curvas: "oficiais" },
    laps: [volta(2, 95_306, true, null, curvas), { ...volta(3, 96_000, false, null, curvas), anulada_m: 2075 }],
  }, "Sakhir", [
    { tipo: "treino", texto: "Curva 4 mais tarde", created_at: "2026-12-23T09:00:00Z", condicoes: { curvas: "oficiais" } },
    { tipo: "treino", texto: "Curva 2 mais tarde", created_at: "2026-12-20T09:00:00Z", condicoes: { inicio: "seco" } },
  ], null);
  const uma = (re: RegExp) => assert.equal((c.match(new RegExp(re, "g")) ?? []).length, 1, `${re}\n${c}`);
  uma(/Car: F2\./);
  uma(/Turn numbers are the circuit's official numbers\./);
  uma(/around T4, 2075 m from the start line/);
  uma(/Decisions from previous debriefs at this track with this car/);
  uma(/\[treino\] Curva 4 mais tarde/);
  uma(/\[treino\] \[other turn numbers\] Curva 2 mais tarde/);
  uma(/\bwhy\b/);
  assert.match(c, /^T4 \| -300 \| 1800 \| 151 \| 2030$/m);
  assert.match(c, /^3 \| T1 \+139 ms, min 74 km\/h \| T4 -300 ms, min 151 km\/h$/m);
  assert.doesNotMatch(c, /the app found on this track|F1 2026/);
});

test("instruções: a melhor curva responde-se com os dados, com cuidado nas voltas anuladas", () => {
  for (const l of ["pt-PT", "pt-BR", "es-ES", "en-GB"] as const) {
    assert.match(instrucoes(l), /best corner, name the turn with the most time gained/);
    assert.match(instrucoes(l), /invalid lap may come from exceeding track limits/);
    assert.match(instrucoes(l), /Never make up why/);
  }
});

test("instruções: resumo, prioridades, setup e o que não se diz, nas 4 línguas", () => {
  for (const l of ["pt-PT", "pt-BR", "es-ES", "en-GB"] as const) {
    const i = instrucoes(l);
    for (const regra of [
      // As prioridades vêm feitas do código; as sessões sem elas continuam com o resumo de sempre.
      /"Worked out by the app" block, follow it: the summary, what went well and the priorities, in that order\. Never add priorities of your own/,
      /asked how it went: the summary, one thing that went well with its proof, the first priority, and ask how the car felt/,
      /Without that block: pace, best lap vs ideal lap if it is given/, /invalid laps with where the game invalidated them, if the data says so/,
      /Asked what to improve or optimise: the first priority not yet discussed, what to do next time, and offer the next one/,
      // Quem pergunta pelo carro não leva uma curva como resposta.
      /Asked about the car: the first one about the car \(fuel, battery, tyres\); if there is none, ask what the car does/,
      // O que não se inventa nem se promete.
      /Never judge without a fact \("solid", "good race"\)/, /Never promise time where the block says it was not measured/,
      /If something was not recorded \(position, other drivers\), say so in a few words and give the closest fact/,
      /Use ONLY the numbers in the session data below\. Never invent/,
      // Setup e travagem.
      /Ask first what the car does and in which part of the turn\. Then ONE change, in one direction, and what they should feel/, /without it, do not say where/,
      /never a certainty, and must be allowed by the game's rules/, /Never give a braking point or a distance to a board/, /they pick their own marker/,
    ]) assert.match(i, regra, l);
  }
});

test("curvas: com a conta da equipa, a tabela diz contra que volta é, e marca as que só se sabem contra a de referência", () => {
  const ler = (medidas?: CurvaMedida[]) => contextoSessao(sessao, "Spa", [], null, medidas);
  const com = ler([{ curva: 1, ms: 139, n: 5, ateAli: false }, { curva: 6, ms: -42, n: 4, ateAli: true }]);
  assert.match(com, /median of the clean laps vs the driver's best lap \(with a \*: only known vs the reference lap of each lap\)/);
  assert.match(com, /^T1 \| 139 \| /m);
  assert.match(com, /^T6 \| -42\* \| /m);
  // Sem nenhuma contra a melhor volta, a tabela é a de sempre e não há asteriscos.
  const antiga = ler([{ curva: 1, ms: 139, n: 5, ateAli: true }]);
  assert.match(antiga, /median delta ms over valid laps vs the reference lap/);
  assert.doesNotMatch(antiga, /^T\d+ \| -?\d+\*/m);
  assert.match(ler(), /median delta ms over valid laps vs the reference lap/);
});

test("curvas: os metros são posições na pista, não distância à curva", () => {
  const c = contextoSessao(sessao, "Spa", [], grelhaMicrosetores(sessao.laps));
  assert.match(c, /from the start line, not distances to the corner/);
  assert.doesNotMatch(c, /from corner start|Last invalid laps/);
});

test("instruções na língua certa", () => {
  assert.match(instrucoes("pt-PT"), /European Portuguese/);
  assert.match(instrucoes("pt-BR"), /você/);
  assert.match(instrucoes("es-ES"), /Spain/);
  assert.match(instrucoes("en-GB"), /British/);
});

test("limparTexto: controlo, invisíveis, tamanho", () => {
  assert.equal(limparTexto("  olá \u200b  mundo ", 100), "olá mundo");
  assert.equal(limparTexto("a\u202eb", 100), "a b");
  assert.equal(limparTexto("linha 1\n\n  linha 2", 100), "linha 1\nlinha 2");
  assert.equal(limparTexto("   ", 100), null);
  assert.equal(limparTexto("abc", 2), null);
  assert.equal(limparTexto(5, 100), null);
});

test("validarResposta: corta o que não serve", () => {
  assert.equal(validarResposta(null), null);
  assert.equal(validarResposta({ resposta: "" , decisoes: [] }), null);
  assert.equal(validarResposta({ resposta: "x".repeat(2001), decisoes: [] }), null);
  const r = validarResposta({
    resposta: "Boa sessão.",
    decisoes: [
      { tipo: "setup", texto: "Menos 1 de asa" },
      { tipo: "hack", texto: "x" },
      { tipo: "alvo", texto: "" },
      { tipo: "nota", texto: "linha\nnova" },
      { tipo: "treino", texto: "Calibração da travagem na 1" },
      { tipo: "alvo", texto: "1:45,0" },
      "lixo",
    ],
  });
  assert.deepEqual(r, {
    resposta: "Boa sessão.",
    decisoes: [
      { tipo: "setup", texto: "Menos 1 de asa" },
      { tipo: "nota", texto: "linha nova" },
      { tipo: "treino", texto: "Calibração da travagem na 1" },
    ],
  });
  assert.deepEqual(validarResposta({ resposta: "Ok" }), { resposta: "Ok", decisoes: [] });
});

test("conversa alterna papéis e começa pelo piloto", () => {
  assert.deepEqual(conversaParaModelo([], null, "Começa"), [{ role: "user", content: "Começa" }]);
  const c = conversaParaModelo(
    [{ papel: "engenheiro", texto: "Resumo" }, { papel: "piloto", texto: "a" }, { papel: "piloto", texto: "b" }],
    "c",
    "Começa",
  );
  assert.deepEqual(c, [
    { role: "user", content: "Começa" },
    { role: "assistant", content: "Resumo" },
    { role: "user", content: "a\n\nb\n\nc" },
  ]);
});

test("continuar por escrito o que se disse por voz: marcado, com quem o disse", () => {
  const escrito: Mensagem[] = [{ papel: "engenheiro", texto: "Resumo" }, { papel: "piloto", texto: "ok" }];
  assert.equal(notaDaVoz(escrito), "", "sem voz, as instruções ficam como sempre");
  const tudo: Mensagem[] = [
    ...escrito,
    { papel: "engenheiro", texto: "Vamos aos pneus.", origem: "voz", especialista: null },
    { papel: "engenheiro", texto: "médios: 2,10% de desgaste por volta.", origem: "voz", especialista: "pneus" },
    { papel: "piloto", texto: "senti-os a cair", origem: "voz", especialista: null },
  ];
  assert.deepEqual(conversaParaModelo(tudo, "e agora por escrito", "Começa"), [
    { role: "user", content: "Começa" },
    { role: "assistant", content: "Resumo" },
    { role: "user", content: "ok" },
    { role: "assistant", content: "[spoken] Vamos aos pneus.\n\n[spoken by the tyre specialist] médios: 2,10% de desgaste por volta." },
    { role: "user", content: "[spoken] senti-os a cair\n\ne agora por escrito" },
  ]);
  assert.match(notaDaVoz(tudo), /carry on from what was said/);
  // Se o modelo copiar uma marca, o piloto não a vê.
  assert.equal(validarResposta({ resposta: "[spoken by the fuel and energy specialist] Vamos. [spoken] Ok." })?.resposta, "Vamos. Ok.");
  assert.equal(validarResposta({ resposta: "[spoken] " }), null);
});
