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
