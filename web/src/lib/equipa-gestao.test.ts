import assert from "node:assert/strict";
import { test } from "node:test";
import { erroEquipa, erroValido, linkConviteEquipa } from "./equipa-gestao.ts";

test("erros da base de dados", () => {
  assert.equal(erroEquipa({ code: "P0001", message: "cheia" }), "cheia");
  assert.equal(erroEquipa({ code: "P0001", message: "outra coisa" }), "falhou");
  assert.equal(erroEquipa({ code: "22023", message: "nome inválido" }), "nome");
  assert.equal(erroEquipa({ code: "42501", message: "plano" }), "falhou");
  assert.equal(erroEquipa(null), "falhou");
  assert.equal(erroValido("plano"), "plano");
  assert.equal(erroValido("<script>"), null);
});

test("link do convite", () => {
  assert.equal(linkConviteEquipa("https://lapsmate.com/x", "pt", "0123456789ab"), "https://lapsmate.com/pt/equipa/0123456789ab");
  assert.equal(linkConviteEquipa(undefined, "en", "0123456789ab"), "https://lapsmate.vercel.app/en/equipa/0123456789ab");
});
