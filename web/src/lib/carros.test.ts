import assert from "node:assert/strict";
import { test } from "node:test";
import {
  carroConhecido, carroF1Valido, carrosF1, categoriaCertaPor, categoriaConfirmada, dizerCarro, nomeCarro, nomeCarroCerto, nomeCarroDaSessao, rotuloCarro,
} from "./carros.ts";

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

test("tabelas: um F1 sem a categoria confirmada não diz F1 2026", () => {
  assert.equal(nomeCarroCerto("f1", true, "pt"), "F1 2026");
  assert.deepEqual(["pt", "br", "es", "en"].map((l) => nomeCarroCerto("f1", false, l)),
    ["Categoria por confirmar", "Categoria não confirmada", "Categoría sin confirmar", "Category not confirmed"]);
  // Estas chaves só existem desde a 0.2.2; nos outros jogos fica como estava.
  assert.equal(nomeCarroCerto("f2", false, "pt"), "F2");
  assert.equal(nomeCarroCerto("carro:?", false, "pt"), "Carro desconhecido");
  assert.equal(nomeCarroCerto("carro:132", false, "pt", "iracing"), null);
});

test("uma linha de várias sessões só tem a categoria certa se todas a tiverem", () => {
  const s = (pista: string, condicoes: unknown, carro = "f1", dia = "20") => ({ created_at: `2026-12-${dia}T10:00:00+00:00`, jogo: "f1-25", pista, carro, condicoes });
  const certa = categoriaCertaPor([
    s("pista:3", { inicio: "Seco", curvas: "oficiais" }), s("pista:3", { inicio: "chuva" }),
    s("pista:5", { inicio: "seco", curvas: "oficiais" }), s("pista:5", { condicao: "SECO" }), s("pista:7", {}), s("pista:9", { inicio: "seco" }, "f2"), s("pista:7", {}, "f1", "12"),
  ]);
  const linha = (pista: string, condicao?: string, carro = "f1") => certa({ pista, carro, condicao });
  assert.equal(linha("pista:3", "seco"), true);
  assert.equal(linha("pista:3", "chuva"), false);
  assert.equal(linha("pista:3"), false, "sem condição: conta a sessão de chuva");
  assert.equal(linha("pista:5", "seco"), false, "a condição compara-se como a base de dados a escreve");
  assert.equal(linha("pista:7", "desconhecida"), false);
  assert.equal(linha("pista:9", "seco", "f2"), true);
  assert.equal(certa({ jogo: "iracing", pista: "pista:7", carro: "f1", condicao: "desconhecida" }), true, "outro jogo: outra linha");
  // Uma linha só das últimas semanas não perde o nome por uma sessão mais antiga.
  assert.deepEqual(["2026-12-14", "2026-12-20", "2026-12-21"].map((desde) => certa({ pista: "pista:7", carro: "f1", desde })), [false, false, true]);
});

test("só as chaves da app são válidas num endereço", () => {
  for (const c of ["f1", "f1-2025", "f2", "formula-0", "formula-8", "formula-255"]) assert.equal(carroF1Valido(c), true, c);
  for (const c of ["", "F1", "f3", "formula-", "formula-08", "formula-1000", "f1\n", "carro:?", null, ["f1"]]) {
    assert.equal(carroF1Valido(c), false, JSON.stringify(c));
  }
});
