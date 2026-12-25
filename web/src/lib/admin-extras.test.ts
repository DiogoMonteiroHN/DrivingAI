import assert from "node:assert/strict";
import { test } from "node:test";
import { AVISO_PCT, megas, ocupado } from "./admin-extras.ts";

const MB = 1024 * 1024;

test("o aviso é aos 210 dos 300 MB, nem antes nem depois", () => {
  assert.equal(ocupado({ bytes: 210 * MB - 1, teto: 300 * MB }), AVISO_PCT - 1);
  assert.equal(ocupado({ bytes: 210 * MB, teto: 300 * MB }), AVISO_PCT);
  assert.equal(ocupado({ bytes: 330 * MB, teto: 300 * MB }), 110);
  assert.deepEqual([ocupado({ bytes: 0, teto: 300 * MB }), ocupado({ bytes: 5, teto: 0 })], [0, 0]);
});

test("os megas são os do limite", () => {
  assert.equal(megas(300 * MB, "pt-PT"), "300 MB");
  assert.equal(megas(1.25 * MB, "pt-PT"), "1,3 MB");
});
