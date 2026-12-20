// Review of b52471e (passo/2.7-morada). Run from the worktree root:
// node --experimental-strip-types --no-warnings --test /tmp/claude-0/s/601613855533/scratchpad/rev27.test.ts
// (imports via absolute path to the worktree at /tmp/rev27; adjust if moved)
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkAddress, type Fetcher, normalizePostal } from "./morada.ts";

const fake = (body: unknown): Fetcher => async () => ({ ok: true, status: 200, text: async () => JSON.stringify(body) });

test("BUG 1: Photon match ignores the locality — wrong city is 'confirmed'", async () => {
  // Real Photon shape for 1100-148 (Lisboa); user claims Faro. Reproduced live on photon.komoot.io.
  const f = fake({ features: [{ properties: { osm_key: "place", osm_value: "postcode", name: "1100-148", city: "Lisboa", countrycode: "PT" } }] });
  const r = await checkAddress(f, { pais: "PT", codigo_postal: "1100-148", localidade: "Faro" });
  assert.notEqual(r.fonte, "photon", "locality Faro must not be confirmed for a Lisboa postcode");
});

test("BUG 2: ViaCEP says the CEP does not exist, but registration is accepted", async () => {
  // Live ViaCEP answer for 99999999 is {"erro":"true"} with HTTP 200.
  const r = await checkAddress(fake({ erro: "true" }), { pais: "BR", codigo_postal: "99999-999", localidade: "X" });
  assert.equal(r.ok, false, "a CEP confirmed non-existent should be rejected, not treated like an outage");
});

test("BUG 3: ViaCEP answers without localidade -> user is hard-rejected", async () => {
  const r = await checkAddress(fake({ cep: "01001-000", uf: "SP" }), { pais: "BR", codigo_postal: "01001-000", localidade: "São Paulo" });
  assert.equal(r.ok, true, "no city to compare should degrade to manual, not reject");
});

test("BUG 4: common real-world spellings falsely rejected", () => {
  assert.equal(normalizePostal("PT", "1000 001"), "1000-001");
  assert.equal(normalizePostal("PT", "1000–001"), "1000-001"); // en dash from copy/paste
  assert.equal(normalizePostal("BR", "01001 000"), "01001-000");
  assert.equal(normalizePostal("PL", "00 950"), "00-950");
  assert.equal(normalizePostal("LT", "LT 01100"), "LT-01100");
  assert.equal(normalizePostal("LV", "LV 1050"), "LV-1050");
  assert.equal(normalizePostal("LU", "L 1009"), "L-1009");
  assert.equal(normalizePostal("DE", "D-10115"), "10115");
  assert.equal(normalizePostal("FI", "FI-00100"), "00100");
  assert.equal(normalizePostal("SE", "SE-111 29"), "111 29");
});

test("NIT 5: timeout does not fire if the fetcher ignores the AbortSignal", async () => {
  const hang: Fetcher = () => new Promise(() => {});
  const t0 = Date.now();
  const r = await Promise.race([
    checkAddress(hang, { pais: "DE", codigo_postal: "10115", localidade: "Berlin" }),
    new Promise((res) => setTimeout(() => res("HUNG"), 6000)),
  ]);
  assert.notEqual(r, "HUNG", `still pending after ${Date.now() - t0} ms`);
});
