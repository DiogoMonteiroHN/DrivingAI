// node --experimental-strip-types --test supabase/functions/_shared/fiscal.test.ts
// (também corre no Deno: `deno test`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { validateCNPJ, validateCPF, validateFiscal, validateNifES, validateNifPT } from "./fiscal.ts";

test("NIF de Portugal", () => {
  assert.equal(validateNifPT("123456789").ok, true);
  assert.equal(validateNifPT("PT 123 456 789").numero, "123456789");
  assert.equal(validateNifPT("123456789").entidade, "pessoa");
  assert.equal(validateNifPT("123456780").ok, false, "dígito errado");
  assert.equal(validateNifPT("12345678").ok, false, "curto");
  assert.equal(validateNifPT("400000000").ok, false, "começa por 4 (sem 45)");
  // 500000000: soma 5×9 = 45 → 45 % 11 = 1 → controlo 0.
  assert.deepEqual(
    [validateNifPT("500000000").ok, validateNifPT("500000000").entidade],
    [true, "empresa"],
  );
});

test("NIF de Espanha: DNI, NIE e CIF", () => {
  assert.equal(validateNifES("12345678Z").ok, true);
  assert.equal(validateNifES("ES12345678-z").ok, true);
  assert.equal(validateNifES("12345678A").ok, false);
  assert.equal(validateNifES("X1234567L").ok, true);
  assert.equal(validateNifES("X1234567T").ok, false);
  assert.equal(validateNifES("B12345674").ok, true, "CIF com algarismo");
  assert.equal(validateNifES("B12345675").ok, false);
  assert.equal(validateNifES("Q1234567D").ok, true, "tipo Q leva letra (4 → D)");
  assert.equal(validateNifES("Q12345674").ok, false, "tipo Q não aceita algarismo");
  assert.equal(validateNifES("lixo").ok, false);
});

test("CPF e CNPJ do Brasil", () => {
  assert.equal(validateCPF("529.982.247-25").ok, true);
  assert.equal(validateCPF("529.982.247-24").ok, false);
  assert.equal(validateCPF("111.111.111-11").ok, false, "todos iguais");
  assert.equal(validateCNPJ("11.222.333/0001-81").ok, true);
  assert.equal(validateCNPJ("11.222.333/0001-82").ok, false);
  assert.equal(validateCNPJ("00.000.000/0000-00").ok, false);
  // Alfanumérico (exemplo publicado pela Receita Federal).
  assert.equal(validateCNPJ("12.ABC.345/01DE-35").ok, true);
});

test("entradas hostis não rebentam e são cortadas", () => {
  for (const tipo of ["NIF", "NIF-ES", "CPF", "CNPJ"] as const) {
    const r = validateFiscal(tipo, "9".repeat(100_000) + "<script>");
    assert.equal(r.ok, false);
    assert.ok(r.numero.length <= 40);
  }
});
