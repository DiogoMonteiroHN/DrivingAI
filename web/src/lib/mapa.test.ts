// node --experimental-strip-types --test web/src/lib/mapa.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { desenho, escolherMapa, mapaValido } from "./mapa.ts";

const pts = Array.from({ length: 12 }, (_, i) => [Math.cos(i / 2) * 500, Math.sin(i / 2) * 250] as [number, number]);
const bom = { pts, curvas: [[1, 500, 0], [2, -500, 0]] };

test("regras do mapa", () => {
  assert.ok(mapaValido(bom));
  assert.ok(mapaValido({ pts, curvas: [] }));
  assert.ok(!mapaValido(null));
  assert.ok(!mapaValido({ pts: pts.slice(0, 9), curvas: [] }));
  assert.ok(!mapaValido({ pts: [...pts, [1, 2, 3]], curvas: [] }));
  assert.ok(!mapaValido({ pts: [...pts, ["1", 2]], curvas: [] }));
  assert.ok(!mapaValido({ pts: [...pts, [200_000, 2]], curvas: [] }));
  assert.ok(!mapaValido({ pts: [...pts, [Number.NaN, 2]], curvas: [] }));
  assert.ok(!mapaValido({ pts, curvas: [[1, 0, 0], [1, 1, 1]] }));
  assert.ok(!mapaValido({ pts, curvas: [[0, 0, 0]] }));
  assert.ok(!mapaValido({ pts, curvas: [[1.5, 0, 0]] }));
  assert.ok(!mapaValido({ pts }));
});

test("mapa da melhor volta válida; senão o mais recente", () => {
  const v = (numero: number, tempo_ms: number | null, valida: boolean, mapa: unknown) => ({ numero, tempo_ms, valida, mapa });
  assert.equal(escolherMapa([]), null);
  assert.equal(escolherMapa([v(1, 90_000, true, { pts: [] })]), null);
  assert.equal(escolherMapa([v(1, 90_000, true, bom), v(2, 89_000, true, bom), v(3, 88_000, false, bom)])?.volta, 2);
  assert.equal(escolherMapa([v(1, 90_000, false, bom), v(4, null, true, bom)])?.volta, 4);
});

test("desenho guarda a proporção e fica dentro da caixa", () => {
  const d = desenho(bom as never, 1000, 60);
  assert.equal(d.largura, 1000);
  assert.ok(d.altura < d.largura);
  const nums = d.contorno.split(/[ ,]/).map(Number);
  assert.ok(nums.every((n) => n >= 60 - 0.1 && n <= 1000 - 60 + 0.1));
  assert.deepEqual(d.curvas.map((c) => c.n), [1, 2]);
});
