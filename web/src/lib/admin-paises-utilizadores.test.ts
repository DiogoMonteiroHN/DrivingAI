import { test } from "node:test";
import assert from "node:assert/strict";
import {
  alvoPais, codigoPais, erroAdmin, estadoPais, idConta, notasPais, termoPesquisa,
} from "./admin-paises-utilizadores.ts";

test("estado e alvo de um país", () => {
  assert.equal(estadoPais("aberto"), "aberto");
  assert.equal(estadoPais("talvez"), null);
  assert.equal(alvoPais("PT"), "PT");
  assert.equal(alvoPais("ue"), "ue");
  assert.equal(alvoPais("ue'; drop table x"), null);
  assert.equal(codigoPais("pt"), null);
  assert.equal(codigoPais("ue"), null);
});

test("id da conta só uuid", () => {
  assert.equal(idConta("00000000-0000-0000-0000-0000000510b1"), "00000000-0000-0000-0000-0000000510b1");
  assert.equal(idConta("1 or 1=1"), null);
});

test("termo da pesquisa", () => {
  assert.equal(termoPesquisa("  din  "), "din");
  assert.equal(termoPesquisa("di"), null);
  assert.equal(termoPesquisa("a".repeat(255)), null);
  assert.equal(termoPesquisa("ab\u202ec"), null);
  assert.equal(termoPesquisa(null), null);
});

test("notas fiscais", () => {
  assert.equal(notasPais("IVA 23 %\r\nOSS"), "IVA 23 %\nOSS");
  assert.equal(notasPais("   "), "");
  assert.equal(notasPais("x".repeat(2001)), null);
  assert.equal(notasPais("a\u0000"), null);
});

test("erros da base de dados", () => {
  assert.equal(erroAdmin("LR429"), "limite");
  assert.equal(erroAdmin("22023"), "invalido");
  assert.equal(erroAdmin("42501"), "geral");
});
