// node --experimental-strip-types --test web/src/lib/progresso.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { linhasProgresso, nomePeriodo, periodoValido } from "./progresso.ts";

const r = (pista: string, inicio: string, melhor_ms: number, condicao = "seco") => ({
  pista, carro: "f1", condicao, inicio, melhor_ms, voltas: 5, consistencia: 80,
});

test("o período mais recente comparado com o anterior em que andou", () => {
  const l = linhasProgresso([
    r("pista:5", "2026-12-07", 91_000),
    r("pista:5", "2026-12-14", 90_500),
    r("pista:5", "2026-11-30", 92_000),
    r("pista:5", "2026-12-14", 99_000, "chuva-forte"),
    r("pista:2", "2026-12-01", 80_000),
  ]);
  assert.equal(l.length, 3);
  const seco = l.find((x) => x.pista === "pista:5" && x.condicao === "seco");
  assert.equal(seco?.atual.inicio, "2026-12-14");
  assert.equal(seco?.anterior?.inicio, "2026-12-07");
  assert.equal(seco?.diferenca, -500);
  const chuva = l.find((x) => x.condicao === "chuva-forte");
  assert.equal(chuva?.anterior, null);
  assert.equal(chuva?.diferenca, null);
  // Mais recente primeiro.
  assert.equal(l[l.length - 1].pista, "pista:2");
});

test("linhas estranhas saem", () => {
  assert.deepEqual(linhasProgresso([r("x", "ontem", 1), r("x", "2026-01-01", 0)]), []);
});

test("período e nomes", () => {
  assert.equal(periodoValido("month"), "month");
  assert.equal(periodoValido("dia"), "week");
  assert.equal(periodoValido(undefined), "week");
  assert.equal(nomePeriodo("year", "2026-01-01", "pt-PT", "{data}"), "2026");
  assert.match(nomePeriodo("month", "2026-12-01", "pt-PT", "{data}"), /dezembro/);
  assert.match(nomePeriodo("week", "2026-12-14", "pt-PT", "Semana de {data}"), /^Semana de 14/);
});
