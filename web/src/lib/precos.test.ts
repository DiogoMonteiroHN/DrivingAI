// node --experimental-strip-types --test web/src/lib/precos.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { centimos, lerPrecosPublicos, mudancaGrande, valorDeReferencia } from "./precos.ts";

test("centimos: vírgula ou ponto, com ou sem €; fora dos limites é null", () => {
  assert.equal(centimos("14,99"), 1499);
  assert.equal(centimos("149.9"), 14990);
  assert.equal(centimos(" 37,90 € "), 3790);
  assert.equal(centimos("379"), 37900);
  for (const mau of ["", "abc", "0,50", "14,999", "-5", "1e3", "1 000 000,00", "14,99,1"]) assert.equal(centimos(mau), null, mau);
});

test("lerPrecosPublicos: só linhas válidas", () => {
  assert.deepEqual(lerPrecosPublicos(null), []);
  assert.deepEqual(lerPrecosPublicos([
    { plano: "pro", periodo: "mensal", valor_cents: 1499, moeda: "EUR" },
    { plano: "max", periodo: "mensal", valor_cents: 3690, moeda: "EUR" },
    { plano: "pro", periodo: "anual", valor_cents: 14.99, moeda: "EUR" },
    { plano: "equipa", periodo: "anual", valor_cents: 37900, moeda: "USD" },
  ]), [{ plano: "pro", periodo: "mensal", valor_cents: 1499, moeda: "EUR" }]);
});

test("mudancaGrande: apanha a vírgula esquecida", () => {
  assert.equal(mudancaGrande(1499, 149900), true);
  assert.equal(mudancaGrande(1499, 700), true);
  assert.equal(mudancaGrande(1499, 1399), false);
  assert.equal(mudancaGrande(1499, 2998), false);
});

test("valorDeReferencia: o preço em uso, o decidido ou, no lugar extra, um terço do Equipa", () => {
  const l = (plano: string, valor_cents: number, ativo = true) => ({ plano, periodo: "mensal", ativo, valor_cents });
  assert.equal(valorDeReferencia("pro_mensal", [l("pro", 1490), l("pro", 999, false)]), 1490);
  assert.equal(valorDeReferencia("pro_anual", [l("pro", 1490)]), 14990);
  assert.equal(valorDeReferencia("lugar_mensal", [l("equipa", 3000)]), 1000);
  assert.equal(valorDeReferencia("lugar_mensal", []), 1263);
  assert.equal(valorDeReferencia("lugar_mensal", [l("equipa", 3000), l("lugar", 1190)]), 1190);
});
