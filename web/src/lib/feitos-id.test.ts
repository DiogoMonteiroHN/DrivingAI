import { test } from "node:test";
import assert from "node:assert/strict";
import { idRonda, lerFeito, letraDetalhe, textoCartao } from "./feitos-id.ts";

test("só aceita feitos com forma conhecida", () => {
  assert.deepEqual(lerFeito("licenca", "nivel"), { tipo: "licenca", id: "nivel" });
  assert.deepEqual(lerFeito("programa", "limites"), { tipo: "programa", id: "limites" });
  assert.deepEqual(lerFeito("ronda", idRonda(29701, 2)), { tipo: "ronda", id: "29701-2" });
  assert.equal(lerFeito("licenca", "elite"), null);
  assert.equal(lerFeito("programa", "inventado"), null);
  assert.equal(lerFeito("ronda", "1-2; drop"), null);
  assert.equal(lerFeito("outro", "x"), null);
  assert.equal(lerFeito("ronda", ["1-2"]), null);
});

test("texto do cartão só com caracteres da fonte, cortado", () => {
  assert.equal(textoCartao("Taça 🏆 de Inverno"), "Taça de Inverno");
  assert.equal(textoCartao("Copa 冬 — 1.º lugar · “Spa”"), "Copa — 1.º lugar · “Spa”");
  assert.equal(textoCartao("Łódź Ring"), "Łódź Ring");
  assert.equal(textoCartao("a".repeat(100), 20), `${"a".repeat(19)}…`);
  assert.ok(letraDetalhe("x".repeat(80)) < letraDetalhe("Nacional"));
});
