// node --experimental-strip-types --test web/src/lib/tempos.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { deltaMs, diferenca, idPista, melhorVolta, segundosSemSinal, tempoVolta } from "./tempos.ts";
import { segundos } from "./microsetores.ts";

test("tempo de volta", () => {
  assert.equal(tempoVolta(83_456), "1:23.456");
  assert.equal(tempoVolta(60_000), "1:00.000");
  assert.equal(tempoVolta(9_005), "0:09.005");
  assert.equal(tempoVolta(null), "—");
  assert.equal(tempoVolta(0), "—");
  assert.equal(tempoVolta(Number.NaN), "—");
});

test("melhor volta só entre as válidas com tempo", () => {
  assert.equal(melhorVolta([{ tempo_ms: 80_000, valida: false }, { tempo_ms: 82_000, valida: true }, { tempo_ms: null, valida: true }]), 82_000);
  assert.equal(melhorVolta([{ tempo_ms: 80_000, valida: false }]), null);
  assert.equal(melhorVolta([]), null);
});

test("id da pista", () => {
  assert.equal(idPista("pista:5"), 5);
  assert.equal(idPista("pista:1234"), 1234);
  assert.equal(tempoVolta(59_999.6), "1:00.000");
  assert.equal(idPista("pista:?"), null);
  assert.equal(idPista("Portimão"), null);
});

test("diferença para a melhor", () => {
  assert.equal(diferenca(83_801, 83_456), "+0.345");
  assert.equal(diferenca(83_456, 83_456), "0.000");
  assert.equal(diferenca(83_000, 83_456), "−0.456");
  assert.equal(diferenca(null, 83_456), "—");
  assert.equal(diferenca(83_000, null), "—");
});

test("diferença por curva", () => {
  assert.equal(deltaMs(345), "+0.345");
  assert.equal(deltaMs(-45), "−0.045");
  assert.equal(deltaMs(0), "0.000");
  assert.equal(deltaMs(null), "—");
});

test("tempos com o separador da língua (vírgula em pt, br e es)", () => {
  assert.equal(tempoVolta(83_456, ","), "1:23,456");
  assert.equal(deltaMs(345, ","), "+0,345");
  assert.equal(deltaMs(-45, ","), "−0,045");
  assert.equal(deltaMs(0, ","), "0,000");
  assert.equal(diferenca(84_000, 83_655, ","), "+0,345");
  assert.equal(tempoVolta(83_456), "1:23.456");
  assert.equal(segundosSemSinal(-300, ","), "0,300");
  assert.equal(segundos(3412, ","), "3,412");
});
