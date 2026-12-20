// Revisão independente 2 (passo 2.1): falhas confirmadas em fiscal.ts. Hoje falham.
// Copiar para supabase/functions/_shared/ e correr com node --experimental-strip-types --test.
import { test } from "node:test";
import assert from "node:assert/strict";
import { validateFiscal, validateNifES, validateNifPT } from "./fiscal.ts";

test("PT: prefixo 78 existe (atribuição oficiosa, não residentes VAT refund)", () => {
  // 7×9 + 8×8 = 127; 127 % 11 = 6 → controlo 5.
  assert.equal(validateNifPT("780000005").ok, true);
});

test("PT: prefixo 8 (empresário em nome individual) já não é atribuído", () => {
  assert.equal(validateNifPT("800000005").ok, false);
});

test("ES: NIF K/L/M (letra do DNI sobre os 7 algarismos)", () => {
  // 1234567 % 23 = 19 → L
  assert.equal(validateNifES("K1234567L").ok, true);
  assert.equal(validateNifES("M1234567L").ok, true);
  assert.equal(validateNifES("M1234567A").ok, false);
});

test("ES: CIF tipo R (entidades religiosas) leva letra", () => {
  assert.equal(validateNifES("R12345674").ok, false);
  assert.equal(validateNifES("R1234567D").ok, true);
});

test("entrada que não é texto (JSON hostil) não rebenta", () => {
  for (const v of [123456789, null, undefined, {}, ["123456789"]]) {
    assert.doesNotThrow(() => validateNifPT(v as unknown as string));
    assert.equal(validateNifPT(v as unknown as string).ok, false);
  }
});

test("tipo desconhecido (ex.: IVA-UE, que billing_details aceita) devolve falha, não undefined", () => {
  const r = validateFiscal("IVA-UE" as never, "PT123456789");
  assert.ok(r, "devolveu undefined");
  assert.equal(r.ok, false);
});
