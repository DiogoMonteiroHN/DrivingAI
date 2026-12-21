import assert from "node:assert/strict";
import { test } from "node:test";
import { erroMorada, validarPerfil } from "./perfil.ts";

test("perfil: as regras do registo", () => {
  assert.deepEqual(validarPerfil({ nome: " Ana\u0007 ", apelido: "Silva", nome_publico: " ana_s " }),
    { ok: true, campos: { nome: "Ana", apelido: "Silva", nome_publico: "ana_s" } });
  assert.deepEqual(validarPerfil({ nome: "", apelido: "Silva", nome_publico: "ana_s" }), { ok: false, campo: "nome" });
  assert.deepEqual(validarPerfil({ nome: "Ana", apelido: "x".repeat(81), nome_publico: "ana_s" }), { ok: false, campo: "apelido" });
  assert.deepEqual(validarPerfil({ nome: "Ana", apelido: "S", nome_publico: "ân" }), { ok: false, campo: "nome_publico" });
  assert.deepEqual(validarPerfil({ nome: "Ana", apelido: "S", nome_publico: "ana silva" }), { ok: false, campo: "nome_publico" });
  assert.deepEqual(validarPerfil({ nome: 1, apelido: "S", nome_publico: "ana_s" }), { ok: false, campo: "nome" });
});

test("erros da função da morada", () => {
  assert.equal(erroMorada(400, "campo:rua"), "campo");
  assert.equal(erroMorada(400, "morada:código postal com formato errado"), "morada");
  assert.equal(erroMorada(400, "pais"), "pais");
  assert.equal(erroMorada(429, "muitas"), "muitas");
  assert.equal(erroMorada(401, null), "sessao");
  assert.equal(erroMorada(500, "<x>"), "erro");
});
