import assert from "node:assert/strict";
import { test } from "node:test";
import {
  contextoSessao, conversaParaModelo, instrucoes, limparTexto, type SessaoDebrief, validarResposta,
} from "./debrief.ts";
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
  assert.match(c, /3 \| T4 \+10999 ms, min 24 km\/h; T1 \+139 ms, min 74 km\/h/);
  assert.doesNotMatch(c, /T3 |Ideal lap/);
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
  assert.match(c, /\n4 \| not near a measured corner, 1200 m from the start line/);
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
