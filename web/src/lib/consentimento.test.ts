import { test } from "node:test";
import assert from "node:assert/strict";
import { caminhoSeguro, paginaComPixeis, cookiesDosPixeis, cspPixeis, idsPixeis, lerConsentimento, temPixeis, valorConsentimento } from "./consentimento.ts";

test("sem ids não há pixels (desligados por omissão); ids com forma errada ficam desligados", () => {
  assert.equal(temPixeis(idsPixeis(() => undefined)), false);
  assert.deepEqual(idsPixeis((k) => ({ META_PIXEL_ID: "12<script>", GOOGLE_TAG_ID: "UA-123" } as Record<string, string>)[k]), { meta: null, google: null });
  assert.deepEqual(idsPixeis((k) => ({ META_PIXEL_ID: " 123456789012345 ", GOOGLE_TAG_ID: "G-ABC123XYZ" } as Record<string, string>)[k]),
    { meta: "123456789012345", google: "G-ABC123XYZ" });
  assert.equal(idsPixeis((k) => (k === "GOOGLE_TAG_ID" ? "AW-1234567" : undefined)).google, "AW-1234567");
});

test("só vale a escolha da versão atual", () => {
  assert.equal(lerConsentimento(valorConsentimento("aceito")), "aceito");
  assert.equal(lerConsentimento(valorConsentimento("recusado")), "recusado");
  assert.equal(lerConsentimento("0:aceito"), null);
  assert.equal(lerConsentimento("aceito"), null);
  assert.equal(lerConsentimento(undefined), null);
});

test("a CSP só se abre para os pixels configurados", () => {
  assert.deepEqual(cspPixeis({ meta: null, google: null }), { script: [], img: [], connect: [], frame: [] });
  const m = cspPixeis({ meta: "123456", google: null });
  assert.deepEqual(m.script, ["https://connect.facebook.net"]);
  assert.ok(!m.connect.some((c) => c.includes("google")));
  assert.ok(cspPixeis({ meta: null, google: "G-ABCD" }).script.includes("https://www.googletagmanager.com"));
});

test("cookies dos pixels a apagar e caminho de volta seguro", () => {
  assert.deepEqual(cookiesDosPixeis(["sb-x", "_ga", "_ga_ABC", "_fbp", "lapsmate-tema", "_gcl_au", "_gcl_aw", "_gat_x", "_gac_1"]),
    ["_ga", "_ga_ABC", "_fbp", "_gcl_au", "_gcl_aw", "_gat_x", "_gac_1"]);
  assert.equal(caminhoSeguro("pt", "/pt/conta/plano"), "/pt/conta/plano");
  assert.equal(caminhoSeguro("pt", "/pt"), "/pt");
  assert.equal(caminhoSeguro("pt", "https://mau.example"), "/pt");
  assert.equal(caminhoSeguro("pt", "//mau.example"), "/pt");
  assert.equal(caminhoSeguro("pt", "/pt/../x"), "/pt");
  assert.equal(caminhoSeguro("pt", "/en/conta"), "/pt");
  assert.equal(caminhoSeguro("pt", "/pt/a?b=1"), "/pt");
});

test("pixels só nas páginas públicas de apresentação", () => {
  for (const c of ["/pt", "/pt/registo", "/pt/termos", "/pt/privacidade", "/pt/cookies"]) assert.ok(paginaComPixeis("pt", c), c);
  for (const c of ["/pt/conta", "/pt/conta/plano", "/pt/admin/beta", "/pt/registo/abc123", "/pt/piloto/ana", "/pt/equipa/0123456789ab", "/pt/classificacoes", "/en", "/pt/registo/"])
    assert.ok(!paginaComPixeis("pt", c), c);
});
