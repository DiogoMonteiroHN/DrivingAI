// node --experimental-strip-types --test web/src/lib/equipa.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { gruposEquipa, idValido, inicioAtual } from "./equipa.ts";

test("início do período em UTC, semana à segunda", () => {
  const domingo = new Date("2026-12-20T23:30:00Z");
  assert.equal(inicioAtual("week", domingo), "2026-12-14");
  assert.equal(inicioAtual("week", new Date("2026-12-14T00:00:00Z")), "2026-12-14");
  assert.equal(inicioAtual("month", domingo), "2026-12-01");
  assert.equal(inicioAtual("year", domingo), "2026-01-01");
});

test("colegas ordenados, com a diferença para o mais rápido e empates", () => {
  const l = (piloto: string, melhor_ms: number, pista = "pista:5", sou_eu = false) =>
    ({ pista, carro: "f1", condicao: "seco", piloto, sou_eu, melhor_ms, voltas: 3, media_ms: melhor_ms + 500 });
  const g = gruposEquipa([l("b", 90_000), l("a", 89_500, "pista:5", true), l("c", 90_000), l("x", 80_000, "pista:2")]);
  assert.equal(g[0].pista, "pista:5");
  assert.deepEqual(g[0].pilotos.map((p) => [p.piloto, p.posicao, p.atras_ms]), [["a", 1, 0], ["b", 2, 500], ["c", 2, 500]]);
  assert.equal(g[1].pilotos.length, 1);
});

test("id da equipa", () => {
  assert.equal(idValido("00000000-0000-0000-0000-0000000000E9"), "00000000-0000-0000-0000-0000000000e9");
  assert.equal(idValido("x"), null);
  assert.equal(idValido(["a"]), null);
});
