import assert from "node:assert/strict";
import { test } from "node:test";
import { validarEmpresa } from "./empresa-validar.ts";

test("limpa e valida os dados da empresa", () => {
  const r = validarEmpresa({ nome: "  LapsMate,\tLda.\u202e ", email: "Ola@LapsMate.COM", email_privacidade: "", nif: "", morada: "", ral: "" });
  assert.equal(r.erro, null);
  assert.equal(r.valores.nome, "LapsMate, Lda.");
  assert.equal(r.valores.email, "ola@lapsmate.com");
  assert.equal(validarEmpresa({ email: "geral@empresa" }).erro, "email");
  assert.equal(validarEmpresa({ email_privacidade: "a@..pt" }).erro, "email_privacidade");
  assert.equal(validarEmpresa({ email: "a@b.xn--p1ai" }).erro, null, "punycode");
  assert.equal(validarEmpresa({ nome: "x".repeat(161) }).erro, "nome");
});
