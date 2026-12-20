// node --experimental-strip-types --test supabase/functions/_shared/morada.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkAddress, type Fetcher, lookupCep, normalizePostal, SUPPORTED_COUNTRIES } from "./morada.ts";

/** Rede falsa: responde com o que o teste quiser e regista os pedidos. */
function fake(body: unknown, opts: { status?: number; raw?: string; fail?: boolean } = {}) {
  const urls: string[] = [];
  const f: Fetcher = async (url) => {
    urls.push(url);
    if (opts.fail) throw new Error("rede em baixo");
    return {
      ok: (opts.status ?? 200) < 400,
      status: opts.status ?? 200,
      text: async () => opts.raw ?? JSON.stringify(body),
    };
  };
  return { f, urls };
}

test("códigos postais: formatos de cada país aberto", () => {
  assert.equal(SUPPORTED_COUNTRIES.length, 28, "UE-27 + Brasil");
  assert.equal(normalizePostal("PT", "8500000"), "8500-000");
  assert.equal(normalizePostal("pt", " 8500-000 "), "8500-000");
  assert.equal(normalizePostal("PT", "850-000"), null);
  assert.equal(normalizePostal("BR", "01001000"), "01001-000");
  assert.equal(normalizePostal("ES", "28013"), "28013");
  assert.equal(normalizePostal("ES", "99000"), null, "província 99 não existe");
  assert.equal(normalizePostal("NL", "1012ab"), "1012 AB");
  assert.equal(normalizePostal("PL", "00950"), "00-950");
  assert.equal(normalizePostal("IE", "d02 x285"), "D02 X285");
  assert.equal(normalizePostal("LU", "1234"), "L-1234");
  assert.equal(normalizePostal("GB", "SW1A 1AA"), null, "país fechado");
  assert.equal(normalizePostal("PT", 8500000), null, "não é texto");
  assert.equal(normalizePostal("PT", "8".repeat(1000)), null);
});

test("Brasil: o CEP preenche a morada (ViaCEP)", async () => {
  const { f, urls } = fake({
    cep: "01001-000",
    logradouro: "Praça da Sé",
    bairro: "Sé",
    localidade: "São Paulo",
    uf: "SP",
  });
  const c = await lookupCep(f, "01001-000");
  assert.deepEqual(c, { cep: "01001-000", rua: "Praça da Sé", bairro: "Sé", localidade: "São Paulo", regiao: "SP" });
  assert.equal(urls[0], "https://viacep.com.br/ws/01001000/json/");
  assert.equal(await lookupCep(fake({ erro: true }).f, "99999-999"), null, "CEP inexistente");
  assert.equal(await lookupCep(fake(null, { fail: true }).f, "01001-000"), null, "rede em baixo");
  assert.equal(await lookupCep(fake(null, { raw: "<html>" }).f, "01001-000"), null, "JSON estragado");
  assert.equal(await lookupCep(fake(null, { raw: "x".repeat(300_000) }).f, "01001-000"), null, "resposta enorme");
  // Campos estranhos vêm limpos.
  const odd = await lookupCep(fake({ uf: "São", localidade: 42, logradouro: "x".repeat(500) }).f, "01001000");
  assert.deepEqual(odd, { cep: "01001-000", rua: undefined, bairro: undefined, localidade: undefined, regiao: undefined });
});

test("checkAddress: Brasil compara a cidade com o CEP", async () => {
  const via = fake({ localidade: "São Paulo", uf: "SP" }).f;
  assert.deepEqual(await checkAddress(via, { pais: "BR", codigo_postal: "01001000", localidade: "sao paulo" }), {
    ok: true,
    codigo_postal: "01001-000",
    fonte: "viacep",
  });
  const r = await checkAddress(via, { pais: "BR", codigo_postal: "01001000", localidade: "Rio de Janeiro" });
  assert.equal(r.ok, false);
  // Serviço em baixo: não bloqueia, fica por confirmar.
  const down = await checkAddress(fake(null, { status: 503 }).f, { pais: "BR", codigo_postal: "01001000", localidade: "São Paulo" });
  assert.deepEqual([down.ok, down.fonte], [true, "manual"]);
});

test("checkAddress: UE pelo Photon", async () => {
  const photon = fake({
    features: [{ properties: { countrycode: "PT", postcode: "8500-000", city: "Portimão" } }],
  });
  const ok = await checkAddress(photon.f, { pais: "PT", codigo_postal: "8500000", localidade: "Portimão" });
  assert.deepEqual(ok, { ok: true, codigo_postal: "8500-000", fonte: "photon" });
  assert.ok(photon.urls[0].startsWith("https://photon.komoot.io/api/?q=8500-000%20Portim%C3%A3o"));
  // Forma real do Photon para um código postal (visto em 20/12/2026).
  const real = fake({
    features: [{ properties: { osm_key: "place", osm_value: "postcode", name: "1100-148", city: "Lisboa", countrycode: "PT" } }],
  }).f;
  assert.equal((await checkAddress(real, { pais: "PT", codigo_postal: "1100148", localidade: "Lisboa" })).fonte, "photon");
  // Encontrado noutro país ou sem resultado: fica por confirmar (não confirmada).
  const other = fake({ features: [{ properties: { countrycode: "ES", postcode: "8500-000" } }] }).f;
  assert.equal((await checkAddress(other, { pais: "PT", codigo_postal: "8500-000", localidade: "X" })).fonte, "manual");
  const hostile = fake({ features: "nada" }).f;
  assert.equal((await checkAddress(hostile, { pais: "PT", codigo_postal: "8500-000", localidade: "X" })).fonte, "manual");
  // Erros do próprio piloto.
  const net = fake({}).f;
  assert.equal((await checkAddress(net, { pais: "GB", codigo_postal: "SW1A 1AA", localidade: "London" })).ok, false);
  assert.equal((await checkAddress(net, { pais: "PT", codigo_postal: "85", localidade: "Faro" })).ok, false);
  assert.equal((await checkAddress(net, { pais: "PT", codigo_postal: "8500-000", localidade: "" })).ok, false);
});
