import assert from "node:assert/strict";
import { test } from "node:test";
import { lerClassificacao, lerDefinicoes, pistaValida } from "./pagina-publica.ts";

test("pista: só texto curto, sem caracteres de controlo", () => {
  assert.equal(pistaValida("pista:10"), "pista:10");
  assert.equal(pistaValida("  Spa  "), "  Spa  ", "não apara (tem de bater com a guardada)");
  assert.equal(pistaValida(""), null);
  assert.equal(pistaValida("a".repeat(61)), null);
  assert.equal(pistaValida("Spa\n"), null);
  assert.equal(pistaValida("S\u0000pa"), null);
  assert.equal(pistaValida(10), null);
});

test("filtros das classificações com valores de omissão", () => {
  assert.deepEqual(lerClassificacao({}), { jogo: "f1-25", carro: "f1", pista: null, condicao: null, nivel: null });
  assert.deepEqual(lerClassificacao({ jogo: "f1-25", carro: "f2", pista: "pista:3", condicao: "chuva-forte", nivel: "nacional" }),
    { jogo: "f1-25", carro: "f2", pista: "pista:3", condicao: "chuva-forte", nivel: "nacional" });
  assert.equal(lerClassificacao({ carro: "compra já" }).carro, "f1", "carro inventado");
  assert.equal(lerClassificacao({ nivel: "campeao" }).nivel, null, "nível inventado");
  assert.equal(lerClassificacao({ jogo: "iracing" }).jogo, "f1-25", "iRacing ainda sem página pública");
  assert.deepEqual(lerClassificacao({ jogo: "outro", pista: ["a", "b"], condicao: "neve" }),
    { jogo: "f1-25", carro: "f1", pista: null, condicao: null, nivel: null });
});

test("definições: caixas marcadas e só pistas por onde o piloto andou", () => {
  const f = new FormData();
  f.set("melhor", "1");
  f.set("datas", "1");
  f.set("pais", "0");
  f.append("pista", "pista:10");
  f.append("pista", "pista:10");
  f.append("pista", "pista:99");
  const d = lerDefinicoes(f, new Set(["pista:10", "pista:3"]));
  assert.deepEqual(d, {
    mostrar_melhor_volta: true, mostrar_ultima_volta: false, mostrar_licenca: false,
    mostrar_datas: true, mostrar_pais: false, todas_pistas: false, pistas_visiveis: ["pista:10"],
  });
});
