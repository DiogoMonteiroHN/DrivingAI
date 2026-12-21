import assert from "node:assert/strict";
import { test } from "node:test";
import { argumentos, consulta, data, lerFiltros, mudancas, valor } from "./admin-auditoria.ts";
import { alturas, custoTotal, diaCurto, porEstado, taxa, temDados } from "./admin-metricas.ts";

test("datas do filtro: só AAAA-MM-DD que existe", () => {
  assert.equal(data("2026-12-21"), "2026-12-21");
  assert.equal(data(["2026-02-28"]), "2026-02-28");
  for (const mau of ["2026-02-30", "21-12-2026", "2026-12-21'", "", undefined, 5, "2026-1-1"]) assert.equal(data(mau), null, String(mau));
});

test("filtros: o que não é conhecido é ignorado", () => {
  const f = lerFiltros({ area: "linguas", acao: "mudar", desde: "2026-12-01", ate: "2026-12-21", meu: "1", antes: "42" });
  assert.deepEqual(f, { area: "linguas", acao: "mudar", desde: "2026-12-01", ate: "2026-12-21", soMeu: true, antesDe: 42 });
  const m = lerFiltros({ area: "x'; drop", acao: "ROUBAR", desde: "ontem", meu: "sim", antes: "-1" });
  assert.deepEqual(m, { area: null, acao: null, desde: null, ate: null, soMeu: false, antesDe: null });
  assert.equal(lerFiltros({ antes: "0" }).antesDe, null);
  assert.equal(lerFiltros({ antes: "1".repeat(30) }).antesDe, null);
  // Período ao contrário: troca (a base de dados recusaria).
  const t = lerFiltros({ desde: "2026-12-21", ate: "2026-12-01" });
  assert.equal(t.desde, "2026-12-01");
  assert.equal(t.ate, "2026-12-21");
});

test("argumentos e endereço com os filtros", () => {
  const f = lerFiltros({ area: "voz", meu: "1" });
  assert.deepEqual(argumentos(f, 50), {
    p_area: "voz", p_acao: null, p_desde: null, p_ate: null, p_so_meu: true, p_antes_de: null, p_limite: 50,
  });
  assert.equal(consulta(f), "?area=voz&meu=1");
  assert.equal(consulta(f, { antesDe: 10 }), "?area=voz&meu=1&antes=10");
  assert.equal(consulta(lerFiltros({})), "");
});

test("antes e depois em texto", () => {
  assert.equal(valor(null), "—");
  assert.equal(valor(""), "«»");
  assert.equal(valor(0.021), "0.021");
  assert.equal(valor(true), "true");
  assert.equal(valor(["PT", "ES"]), '["PT","ES"]');
  assert.deepEqual(mudancas({ estado: "fechado" }, { estado: "aberto" }), [{ campo: "estado", antes: "fechado", depois: "aberto" }]);
  assert.deepEqual(mudancas(null, { b: 1, a: "x" }), [
    { campo: "a", antes: "—", depois: "x" },
    { campo: "b", antes: "—", depois: "1" },
  ]);
  assert.deepEqual(mudancas({ pista: "Spa" }, null, "-"), [{ campo: "pista", antes: "Spa", depois: "-" }]);
  assert.deepEqual(mudancas([1], "x"), []);
});

test("métricas: sem dados, taxas e barras", () => {
  assert.equal(temDados([0, 0, 0]), false);
  assert.equal(temDados([]), false);
  assert.equal(temDados([0, 2]), true);
  assert.equal(taxa(1, 4), 25);
  assert.equal(taxa(1, 3), 33.3);
  assert.equal(taxa(0, 0), null);
  assert.equal(taxa(1, -1), null);
  assert.deepEqual(alturas([0, 5, 10]), [0, 50, 100]);
  assert.deepEqual(alturas([0, 0]), [0, 0]);
  assert.deepEqual(porEstado([
    { estado: "ativa", plano: "pro", periodo: "mensal", n: 2 },
    { estado: "ativa", plano: "equipa", periodo: "anual", n: 1 },
    { estado: "cancelada", plano: "pro", periodo: null, n: 3 },
  ]), { ativa: 3, cancelada: 3 });
  assert.equal(custoTotal({ bytes_voltas: 0, caracteres_voz: 0, eur_armazenamento_mes: null, eur_voz: null }), null);
  assert.equal(custoTotal({ bytes_voltas: 0, caracteres_voz: 0, eur_armazenamento_mes: "0.10", eur_voz: 0.3 }), 0.4);
  assert.equal(custoTotal({ bytes_voltas: 0, caracteres_voz: 0, eur_armazenamento_mes: null, eur_voz: 0.3 }), null);
  assert.equal(custoTotal({ bytes_voltas: 0, caracteres_voz: 0, eur_armazenamento_mes: 0, eur_voz: 0 }), 0);
  assert.equal(diaCurto("2026-12-21"), "21/12");
});
