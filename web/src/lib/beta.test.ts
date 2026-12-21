import { test } from "node:test";
import assert from "node:assert/strict";
import { lerDecisao, lerFeedback, lerInscricao, textoValido } from "./beta.ts";

function fd(pares: [string, string][]): FormData {
  const f = new FormData();
  for (const [k, v] of pares) f.append(k, v);
  return f;
}

test("inscrição exige jogo e consentimento", () => {
  assert.equal(lerInscricao(fd([["jogo", "acc"]])), null);
  assert.equal(lerInscricao(fd([["consinto", "1"]])), null);
  assert.equal(lerInscricao(fd([["jogo", "gt7"], ["consinto", "1"]])), null);
  assert.deepEqual(lerInscricao(fd([["jogo", "acc"], ["jogo", "acc"], ["jogo", "f1-25"], ["consinto", "1"], ["motivo", "  ajudo  "]])),
    { jogos: ["acc", "f1-25"], motivo: "ajudo" });
});

test("motivo e feedback recusam texto longo ou com caracteres escondidos", () => {
  assert.equal(textoValido("a".repeat(501), 500, true), null);
  assert.equal(textoValido("ola\u202eaaa", 500, true), null);
  assert.equal(textoValido("   ", 10, false), null);
  assert.equal(lerFeedback(fd([["area", "preco"], ["texto", "x"]])), null);
  assert.equal(lerFeedback(fd([["area", "app"], ["texto", "a".repeat(2001)]])), null);
  assert.deepEqual(lerFeedback(fd([["area", "voz"], ["texto", " baixa demais "]])), { area: "voz", texto: "baixa demais" });
});

test("decisão do Super Admin", () => {
  assert.equal(lerDecisao(fd([["nome", "a b"], ["estado", "recusado"]])), null);
  assert.equal(lerDecisao(fd([["nome", "ana_1"], ["estado", "pendente"]])), null);
  assert.equal(lerDecisao(fd([["nome", "ana_1"], ["estado", "ativo"], ["ate", "amanhã"]])), null);
  assert.equal(lerDecisao(fd([["nome", "ana_1"], ["estado", "ativo"], ["ate", "2027-02-31"]])), null);
  assert.deepEqual(lerDecisao(fd([["nome", "ana_1"], ["estado", "ativo"], ["ate", "2027-03-31"]])), { nome: "ana_1", estado: "ativo", ate: "2027-03-31" });
  assert.deepEqual(lerDecisao(fd([["nome", "ana_1"], ["estado", "terminado"], ["ate", "x"]])), { nome: "ana_1", estado: "terminado", ate: null });
});
