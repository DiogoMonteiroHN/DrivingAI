// Revisão independente (passo 2.4): testes que falham hoje. Copiar para
// supabase/functions/_shared/ ao lado de licenca.ts.
import { test } from "node:test";
import assert from "node:assert/strict";
import { consistencia, falta, pontos } from "./licenca.ts";

test("consistência: muitas voltas não rebentam a pilha (Math.min(...v))", () => {
  const v = new Array(200_000).fill(90_000);
  assert.doesNotThrow(() => consistencia(v));
  assert.equal(consistencia(v), 100);
});

test("consistência: valores enormes mas finitos não dão NaN", () => {
  const c = consistencia([1e308, 1e308, 1e308]);
  assert.ok(c === null || (Number.isFinite(c) && c >= 0 && c <= 100), `deu ${c}`);
});

test("consistência: uma volta mais lenta nunca pode subir a nota (salto nos 107 %)", () => {
  const quase = consistencia([90_000, 90_000, 90_000, 96_290])!; // 106,99 %
  const pior = consistencia([90_000, 90_000, 90_000, 96_310])!; // 107,01 %, mais lenta
  assert.ok(pior <= quase, `volta mais lenta deu ${pior} > ${quase}`);
});

test("pontos: eventos desconhecidos (ex.: vindos de JSON) não dão NaN", () => {
  for (const e of ["__proto__", "toString", "constructor", "hasOwnProperty"]) {
    const p = pontos([e as never, "corrida_limpa"]);
    assert.equal(p, 10, `${e} -> ${p}`);
  }
});

test("pontos: somar sessão a sessão dá o mesmo que somar o histórico", () => {
  const s1 = ["incidente_causado"] as const, s2 = ["corrida_limpa"] as const;
  assert.equal(pontos([...s1]) + pontos([...s2]), pontos([...s1, ...s2]),
    "o corte em 0 por chamada perdoa penalizações se o servidor somar por sessão");
});

test("falta: sem indicador de segurança não se pede 'mais 40 de segurança'", () => {
  const f = falta({ pontos: 100, seguranca: null, corridas_limpas: 5 })!;
  // Falta é km (MIN_KM_SEGURANCA), não pontos de segurança; o valor numérico engana.
  assert.notEqual(f.seguranca, 40);
});
