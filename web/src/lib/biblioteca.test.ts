import assert from "node:assert/strict";
import { test } from "node:test";
import { lerFiltros, linhasDoSetup } from "./biblioteca.ts";

test("filtros do endereço", () => {
  assert.deepEqual(lerFiltros({ pista: "5", condicao: "seco", tipo: "corrida", ordem: "copias" }),
    { pista: "pista:5", condicao: "seco", tipo: "corrida", ordem: "copias" });
  assert.deepEqual(lerFiltros({ pista: "x", condicao: "neve", tipo: ["a"], ordem: "nada" }),
    { pista: null, condicao: null, tipo: null, ordem: "tempo" });
  assert.equal(lerFiltros({ pista: "1234" }).pista, null);
});

test("linhas do setup", () => {
  assert.deepEqual(linhasDoSetup({ asa_frente: 30, ok: true, pneus_psi: { te: 22.5, x: "y" }, mau: "texto" }),
    [["asa_frente", 30], ["ok", true], ["pneus_psi", [["te", 22.5]]]]);
  assert.deepEqual(linhasDoSetup(null), []);
  assert.deepEqual(linhasDoSetup([1]), []);
});
