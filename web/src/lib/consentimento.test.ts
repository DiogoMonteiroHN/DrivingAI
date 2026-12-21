import { test } from "node:test";
import assert from "node:assert/strict";
import { caminhoSeguro, fornecedoresAtivos, paginaComPixeis, cookiesDosPixeis, cspPixeis, idsPixeis, lerConsentimento, temPixeis, valorConsentimento } from "./consentimento.ts";

test("sem ids não há pixels (desligados por omissão); ids com forma errada ficam desligados", () => {
  assert.equal(temPixeis(idsPixeis(() => undefined)), false);
  assert.deepEqual(idsPixeis((k) => ({ META_PIXEL_ID: "12<script>", GOOGLE_TAG_ID: "UA-123" } as Record<string, string>)[k]), { meta: null, google: null, tiktok: null });
  assert.deepEqual(idsPixeis((k) => ({ META_PIXEL_ID: " 123456789012345 ", GOOGLE_TAG_ID: "G-ABC123XYZ" } as Record<string, string>)[k]),
    { meta: "123456789012345", google: "G-ABC123XYZ", tiktok: null });
  assert.equal(idsPixeis((k) => (k === "GOOGLE_TAG_ID" ? "AW-1234567" : undefined)).google, "AW-1234567");
});

test("só vale a escolha da versão atual e com os fornecedores ativos aceites", () => {
  const mg = { meta: "123456", google: "G-ABCD", tiktok: null };
  const mgt = { ...mg, tiktok: "CABCDEFGHIJ1234567" };
  assert.equal(valorConsentimento("aceito", mg), "2:aceito:google,meta");
  assert.equal(lerConsentimento(valorConsentimento("aceito", mg), mg), "aceito");
  assert.equal(lerConsentimento(valorConsentimento("recusado", mg), mgt), "recusado");
  // Aceitou Meta e Google; entra o TikTok: volta a perguntar-se.
  assert.equal(lerConsentimento(valorConsentimento("aceito", mg), mgt), null);
  // Aceitou os três; o Diogo desliga um: continua aceite para os que ficam.
  assert.equal(lerConsentimento(valorConsentimento("aceito", mgt), mg), "aceito");
  // Escolha da versão 1 (antes desta mudança) já não vale.
  assert.equal(lerConsentimento("1:aceito", mg), null);
  assert.equal(lerConsentimento("1:recusado", mg), null);
  assert.equal(lerConsentimento("2:aceito:meta;x", mg), null);
  assert.equal(lerConsentimento(undefined, mg), null);
  assert.equal(lerConsentimento("2:aceito:tiktok,meta,google,meta", mgt), "aceito", "duplicados e ordem");
  assert.equal(lerConsentimento("2:aceito:", mg), null, "lista vazia");
  // O banner mostrou Meta e Google; entretanto ligou-se o TikTok: só se guardam os mostrados.
  assert.equal(valorConsentimento("aceito", mgt, "meta,google"), "2:aceito:google,meta");
  assert.equal(lerConsentimento(valorConsentimento("aceito", mgt, "meta,google"), mgt), null);
});

test("a CSP só se abre para os pixels configurados", () => {
  assert.deepEqual(cspPixeis({ meta: null, google: null, tiktok: null }), { script: [], img: [], connect: [], frame: [] });
  const m = cspPixeis({ meta: "123456", google: null, tiktok: null });
  assert.deepEqual(m.script, ["https://connect.facebook.net"]);
  assert.ok(!m.connect.some((c) => c.includes("google")));
  assert.ok(cspPixeis({ meta: null, google: "G-ABCD", tiktok: null }).script.includes("https://www.googletagmanager.com"));
  const t = cspPixeis({ meta: null, google: null, tiktok: "CABCDEFGHIJ1234567" });
  assert.deepEqual(t.script, ["https://analytics.tiktok.com"]);
  assert.ok(!t.connect.some((c) => /google|facebook/.test(c)));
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

test("TikTok: id validado e só nomeado quando ativo", () => {
  assert.equal(idsPixeis((k) => (k === "TIKTOK_PIXEL_ID" ? "CABCDEFGHIJ1234567" : undefined)).tiktok, "CABCDEFGHIJ1234567");
  assert.equal(idsPixeis((k) => (k === "TIKTOK_PIXEL_ID" ? "abc<script>" : undefined)).tiktok, null);
  assert.deepEqual(fornecedoresAtivos({ meta: null, google: "G-ABCD", tiktok: "CABCDEFGHIJ1234567" }), ["Google", "TikTok"]);
  assert.deepEqual(cookiesDosPixeis(["_ttp", "_tt_enable_cookie", "ttcsid_X", "lapsmate-tema"]), ["_ttp", "_tt_enable_cookie", "ttcsid_X"]);
});
