import assert from "node:assert/strict";
import { test } from "node:test";
import { duracao, euros, intervalo, lerPreco, periodo, somar, tamanho } from "./custos.ts";

test("preços do formulário", () => {
  assert.equal(lerPreco(""), null);
  assert.equal(lerPreco(" 0,02 "), 0.02);
  assert.equal(lerPreco("0.3"), 0.3);
  assert.equal(lerPreco("1000"), 1000);
  for (const mau of ["-1", "1e3", "abc", "1001", "0,00001", "1.2.3"]) assert.equal(lerPreco(mau), undefined, mau);
  assert.equal(lerPreco(null), null);
});

test("período e intervalo", () => {
  assert.equal(periodo("7"), 7);
  assert.equal(periodo("365"), 30);
  assert.equal(periodo(undefined), 30);
  assert.deepEqual(intervalo(7, new Date("2026-12-20T10:00:00Z")), ["2026-12-14", "2026-12-20"]);
  assert.deepEqual(intervalo(1, new Date("2026-03-01T00:30:00Z")), ["2026-03-01", "2026-03-01"]);
});

test("formatos", () => {
  assert.equal(tamanho(3_000_000), "3,0 MB");
  assert.equal(tamanho(2_500_000_000), "2,50 GB");
  assert.equal(euros(null), "—");
  assert.equal(euros("0.45"), "0,45 €");
  assert.equal(euros(0.0001), "0,0001 €");
  assert.equal(euros(0), "0,00 €");
});

test("tempo de conversa e somas", () => {
  assert.deepEqual([0, 45, 60, 750, -3, 59.6].map(duracao), ["0 min", "45 s", "1 min", "12 min 30 s", "0 min", "1 min"]);
  assert.equal(somar([null, null]), null);
  assert.equal(somar([null, 0.4, 0.1]), 0.5);
  assert.equal(somar([0]), 0);
});
