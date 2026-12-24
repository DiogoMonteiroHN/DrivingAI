import assert from "node:assert/strict";
import { test } from "node:test";
import { carroConhecido, carroF1Valido, carrosF1, categoriaConfirmada, dizerCarro, nomeCarro, nomeCarroDaSessao, rotuloCarro } from "./carros.ts";

test("F1 e F2 têm nomes diferentes nas 4 línguas", () => {
  for (const lang of ["pt", "br", "es", "en"]) {
    assert.equal(rotuloCarro("f1", lang), "F1 2026");
    assert.equal(rotuloCarro("f1-2025", lang), "F1 2025");
    assert.equal(rotuloCarro("f2", lang), "F2");
    const nomes = carrosF1(lang).map((c) => c.nome);
    assert.equal(new Set(nomes).size, nomes.length, lang);
  }
  assert.equal(rotuloCarro("formula-1", "es"), "F1 clásico");
  assert.equal(rotuloCarro("formula-1", "en"), "F1 Classic");
});

test("categoria sem nome e carro por saber", () => {
  assert.equal(rotuloCarro("formula-77", "pt"), "Categoria 77");
  assert.equal(rotuloCarro("formula-77", "en"), "Category 77");
  assert.equal(rotuloCarro("carro:?", "br"), "Carro desconhecido");
  assert.equal(rotuloCarro("carro:?", "es"), "Coche desconocido");
});

test("os outros jogos ficam como estavam", () => {
  assert.equal(rotuloCarro("carro:132", "pt", "iracing"), "carro:132");
  assert.equal(rotuloCarro("carro:132", "pt"), "carro:132");
  assert.equal(rotuloCarro("f2", "pt", "iracing"), "f2");
  assert.equal(rotuloCarro("constructor", "pt"), "constructor");
  assert.equal(nomeCarro("f1", "pt", "acc"), null);
  assert.equal(nomeCarro("gt3", "pt"), null);
});

test("quando a tabela diz o carro", () => {
  assert.equal(dizerCarro([]), false);
  assert.equal(dizerCarro(["f1", "f1"]), false);
  assert.equal(dizerCarro(["carro:132"]), false, "um só carro do iRacing: como antes");
  assert.equal(dizerCarro(["f1", "f2"]), true);
  assert.equal(dizerCarro(["f2", "f2"]), true, "só F2: tem de se ver que é F2");
});

test("sem saber o carro, não se diz que dois são iguais", () => {
  assert.deepEqual(["f1", "f2", "formula-8", "carro:?"].map(carroConhecido), [true, true, true, false]);
});

test("a categoria só é certa a partir da app 0.2.2", () => {
  const nova = { inicio: "seco", curvas: "oficiais" };
  assert.equal(categoriaConfirmada("f1-25", "f1", nova), true);
  // Até à 0.2.1, F2 e F1 de 2025 também ficavam como "f1".
  for (const c of [{ inicio: "seco" }, {}, null, "oficiais", { curvas: "outra" }]) assert.equal(categoriaConfirmada("f1-25", "f1", c), false, JSON.stringify(c));
  // As outras chaves nasceram com a 0.2.2.
  for (const c of ["f2", "f1-2025", "formula-8"]) assert.equal(categoriaConfirmada("f1-25", c, null), true, c);
  assert.equal(categoriaConfirmada("f1-25", "carro:?", nova), false);
  // Nos outros jogos a app sempre mandou o carro.
  assert.equal(categoriaConfirmada("iracing", "carro:132", null), true);
});

test("título e lista das sessões: uma sessão antiga não diz F1 2026", () => {
  const s = (carro: string, condicoes: unknown, jogo = "f1-25") => nomeCarroDaSessao({ jogo, carro, condicoes }, "pt");
  assert.equal(s("f1", { inicio: "seco" }), null);
  assert.equal(s("f1", { inicio: "seco", curvas: "oficiais" }), "F1 2026");
  assert.equal(s("f2", { inicio: "seco" }), "F2");
  assert.equal(s("carro:?", null), "Carro desconhecido");
  assert.equal(s("carro:132", null, "iracing"), null);
});

test("só as chaves da app são válidas num endereço", () => {
  for (const c of ["f1", "f1-2025", "f2", "formula-0", "formula-8", "formula-255"]) assert.equal(carroF1Valido(c), true, c);
  for (const c of ["", "F1", "f3", "formula-", "formula-08", "formula-1000", "f1\n", "carro:?", null, ["f1"]]) {
    assert.equal(carroF1Valido(c), false, JSON.stringify(c));
  }
});
