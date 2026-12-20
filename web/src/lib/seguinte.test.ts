// node --experimental-strip-types --test web/src/lib/seguinte.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { caminhoSeguinte } from "./seguinte.ts";

test("só caminhos deste site e desta língua", () => {
  assert.equal(caminhoSeguinte("pt", "/pt/ligar"), "/pt/ligar");
  assert.equal(caminhoSeguinte("pt", "/pt/conta/pcs"), "/pt/conta/pcs");
  for (const mau of [null, "", "/br/ligar", "https://mau.com", "//mau.com", "/pt//mau.com", "/pt/\\mau.com",
    "/pt/ligar?x=1", "/pt/../x", "/pt/ligar#a", "javascript:alert(1)", "/pt/" + "a".repeat(300)]) {
    assert.equal(caminhoSeguinte("pt", mau), "/pt", String(mau));
  }
});
