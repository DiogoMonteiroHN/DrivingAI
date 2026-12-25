import assert from "node:assert/strict";
import { test } from "node:test";
import { nomeDaEquipa } from "./equipas-f1.ts";

test("as equipas da tabela da EA, e só essas", () => {
  assert.equal(nomeDaEquipa(0), "Mercedes");
  assert.equal(nomeDaEquipa(9), "Sauber");
  assert.equal(nomeDaEquipa(168), "Invicta");
  assert.equal(nomeDaEquipa(194), "Sauber");
  assert.equal(nomeDaEquipa(475), "Invicta");
  assert.deepEqual([476, 477, 478, 484, 485, 486].map(nomeDaEquipa), ["Mercedes", "Ferrari", "Red Bull Racing", "McLaren", "Audi", "Cadillac"]);
  assert.equal(nomeDaEquipa(499), "Invicta");
  for (const id of [10, 41, 104, 142, 157, 169, 184, 195, 464, 487, 488, 500, 999, null, undefined]) assert.equal(nomeDaEquipa(id), null, String(id));
});
