// node --experimental-strip-types --test web/src/lib/microsetores.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { grelhaMicrosetores, segundos } from "./microsetores.ts";

const v = (numero: number, ms: number[] | null, valida = true, tempo?: number | null) => ({
  numero,
  valida,
  tempo_ms: tempo === undefined ? (ms ? ms.reduce((a, b) => a + b, 0) : null) : tempo,
  microsetores_ms: ms,
});

test("volta ideal = soma dos melhores microsetores", () => {
  const g = grelhaMicrosetores([v(2, [30_000, 31_000, 29_000]), v(1, [31_000, 30_000, 30_000])]);
  assert.ok(g);
  assert.deepEqual(g.melhores, [30_000, 30_000, 29_000]);
  assert.equal(g.ideal, 89_000);
  assert.equal(g.melhorVolta, 90_000);
  assert.deepEqual(g.voltas.map((x) => x.numero), [1, 2]);
});

test("só voltas válidas com microsetores que batem certo", () => {
  assert.equal(grelhaMicrosetores([]), null);
  assert.equal(grelhaMicrosetores([v(1, null)]), null);
  assert.equal(grelhaMicrosetores([v(1, [1, 2], false)]), null);
  // A soma não dá o tempo da volta, sem tempo, negativo, fracionário, vazio.
  assert.equal(grelhaMicrosetores([v(1, [1, 2], true, 4)]), null);
  assert.equal(grelhaMicrosetores([v(1, [1, 2], true, null)]), null);
  assert.equal(grelhaMicrosetores([v(1, [5, -1])]), null);
  assert.equal(grelhaMicrosetores([v(1, [1.5, 1.5])]), null);
  assert.equal(grelhaMicrosetores([v(1, [])]), null);
  const g = grelhaMicrosetores([v(1, [10, 10]), v(2, [1, 1], false)]);
  assert.deepEqual(g?.melhores, [10, 10]);
});

test("contagens diferentes: fica a que tem mais voltas", () => {
  const g = grelhaMicrosetores([v(1, [10, 10, 10]), v(2, [10, 10]), v(3, [9, 11])]);
  assert.equal(g?.n, 2);
  assert.deepEqual(g?.voltas.map((x) => x.numero), [2, 3]);
  assert.deepEqual(g?.melhores, [9, 10]);
});

test("segundos", () => {
  assert.equal(segundos(3412), "3.412");
  assert.equal(segundos(0), "0.000");
});
