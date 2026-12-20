import assert from "node:assert/strict";
import { test } from "node:test";
import { caminhoCartao, linkCartao, NOME_PUBLICO, nomeDoEndereco } from "./cartao.ts";

test("nome do endereço: nunca lança", () => {
  assert.equal(nomeDoEndereco("Rui_Rapido"), "Rui_Rapido");
  for (const mau of ["%", "%E0", "%25", "a%2Fb", "", "x y"]) assert.equal(nomeDoEndereco(mau), null, mau);
});

test("nome público e endereço do cartão", () => {
  assert.ok(NOME_PUBLICO.test("Rui_Rapido"));
  for (const mau of ["ab", "a b", "x".repeat(25), "../a", "ã_bc"]) assert.ok(!NOME_PUBLICO.test(mau), mau);
  assert.equal(caminhoCartao("pt", "Rui.R"), "/pt/piloto/Rui.R/licenca");
  assert.equal(linkCartao("https://lapsmate.com/x", "en", "rui"), "https://lapsmate.com/en/piloto/rui/licenca");
  assert.equal(linkCartao("nada", "en", "rui"), "https://lapsmate.vercel.app/en/piloto/rui/licenca");
  assert.equal(linkCartao(undefined, "es", "rui"), "https://lapsmate.vercel.app/es/piloto/rui/licenca");
});
