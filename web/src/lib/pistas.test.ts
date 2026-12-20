import assert from "node:assert/strict";
import { test } from "node:test";
import { nomePista, pistasF1, rotuloPista } from "./pistas.ts";

test("nomes da tabela oficial da EA", () => {
  assert.equal(nomePista(0), "Melbourne");
  assert.equal(nomePista(5), "Monaco");
  assert.equal(nomePista(42), "Madrid");
  assert.equal(nomePista(39), "Silverstone (Reverse)");
});

test("ids fora da tabela não inventam nome", () => {
  for (const id of [1, 8, 18, 21, 28, 33, 38, 43, -1, 999]) assert.equal(nomePista(id), null);
  assert.equal(nomePista(5, "pt", "iracing"), null);
});

test("traduz só as palavras comuns", () => {
  assert.equal(nomePista(16, "pt"), "Brasil");
  assert.equal(nomePista(40, "pt"), "Áustria (invertida)");
  assert.equal(nomePista(39, "es"), "Silverstone (inverso)");
  assert.equal(nomePista(5, "es"), "Mónaco");
  assert.equal(nomePista(3, "br"), "Sakhir (Bahrein)");
  assert.equal(nomePista(5, "pt"), "Mónaco");
  assert.equal(nomePista(20, "es"), "Baku (Azerbaiyán)");
  assert.equal(nomePista(2, "pt"), "Xangai");
  assert.equal(nomePista(16, "en"), "Brazil");
});

test("rótulo: nome, modelo com o id, ou o texto como veio", () => {
  assert.equal(rotuloPista("pista:7", "Pista n.º {id}", "pt"), "Silverstone");
  assert.equal(rotuloPista("pista:8", "Pista n.º {id}", "pt"), "Pista n.º 8");
  assert.equal(rotuloPista("Spa", "Pista n.º {id}", "pt"), "Spa");
  assert.equal(rotuloPista("pista:7x", "Pista n.º {id}", "pt"), "pista:7x");
});

test("lista das pistas para filtros", () => {
  const l = pistasF1("pt");
  assert.equal(l.length, 28);
  assert.equal(l[0].nome, "Abu Dhabi");
  assert.ok(l.some((p) => p.id === 16 && p.nome === "Brasil"));
});
