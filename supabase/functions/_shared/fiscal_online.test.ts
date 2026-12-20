// node --experimental-strip-types --test supabase/functions/_shared/fiscal_online.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkCnpj, checkVies, type Fetcher } from "./fiscal_online.ts";

function fake(status: number, body: unknown, opts: { raw?: string; fail?: boolean } = {}) {
  const urls: string[] = [];
  const headers: Record<string, string>[] = [];
  const f: Fetcher = async (url, init) => {
    urls.push(url);
    headers.push(init?.headers ?? {});
    if (opts.fail) throw new Error("rede em baixo");
    return { ok: status < 400, status, text: async () => opts.raw ?? JSON.stringify(body) };
  };
  return { f, urls, headers };
}

test("VIES: válido, inválido e indisponível", async () => {
  const ok = fake(200, { isValid: true, userError: "VALID", name: "EMPRESA LDA", address: "RUA A\n8500-000 PORTIMÃO" });
  assert.deepEqual(await checkVies(ok.f, "PT", "PT 501 964 843"), {
    estado: "valido",
    nome: "EMPRESA LDA",
    morada: "RUA A 8500-000 PORTIMÃO",
  });
  assert.equal(ok.urls[0], "https://ec.europa.eu/taxation_customs/vies/rest-api/ms/PT/vat/501964843");
  // Resposta real de um número inexistente (vista em 20/12/2026).
  const inv = fake(200, { isValid: false, userError: "INVALID", name: "", address: "", viesApproximate: { name: "---" } });
  assert.deepEqual(await checkVies(inv.f, "PT", "123456789"), { estado: "invalido" });
  for (const userError of ["MS_UNAVAILABLE", "TIMEOUT", "MS_MAX_CONCURRENT_REQ"]) {
    assert.equal((await checkVies(fake(200, { isValid: false, userError }).f, "DE", "123456789")).estado, "indisponivel");
  }
  assert.equal((await checkVies(fake(503, {}).f, "PT", "501964843")).estado, "indisponivel");
  assert.equal((await checkVies(fake(200, null, { fail: true }).f, "PT", "501964843")).estado, "indisponivel");
  assert.equal((await checkVies(fake(200, null, { raw: "<html>" }).f, "PT", "501964843")).estado, "indisponivel");
  // Grécia = EL; fora da UE ou lixo nem chega à rede.
  const gr = fake(200, { isValid: true });
  await checkVies(gr.f, "GR", "123456789");
  assert.ok(gr.urls[0].includes("/ms/EL/vat/"));
  const none = fake(200, {});
  assert.equal((await checkVies(none.f, "GB", "123456789")).estado, "invalido");
  assert.equal((await checkVies(none.f, "PT", "../../x")).estado, "invalido");
  assert.equal((await checkVies(none.f, "PT", 123)).estado, "invalido");
  assert.equal(none.urls.length, 0, "não foi à rede com entrada inválida");
});

test("BrasilAPI: só razão social, situação, município e UF (nunca os sócios)", async () => {
  const api = fake(200, {
    razao_social: "PETROLEO BRASILEIRO S A PETROBRAS",
    descricao_situacao_cadastral: "ATIVA",
    municipio: "RIO DE JANEIRO",
    uf: "RJ",
    qsa: [{ nome_socio: "FULANA DE TAL", faixa_etaria: "Entre 71 a 80 anos" }],
    email: "x@y.br",
    ddd_telefone_1: "2100000000",
  });
  const r = await checkCnpj(api.f, "33.000.167/0001-01");
  assert.deepEqual(r, {
    estado: "valido",
    situacao: "ATIVA",
    razao_social: "PETROLEO BRASILEIRO S A PETROBRAS",
    municipio: "RIO DE JANEIRO",
    uf: "RJ",
  });
  assert.ok(!JSON.stringify(r).includes("FULANA") && !JSON.stringify(r).includes("@"));
  assert.equal(api.urls[0], "https://brasilapi.com.br/api/cnpj/v1/33000167000101");
  assert.ok(api.headers[0]["User-Agent"], "sem User-Agent a BrasilAPI recusa");
  assert.equal((await checkCnpj(fake(200, { descricao_situacao_cadastral: "BAIXADA" }).f, "11222333000181")).estado, "invalido");
  // Resposta real a um CNPJ inválido (vista em 20/12/2026).
  assert.equal((await checkCnpj(fake(400, { message: "CNPJ inválido.", type: "bad_request" }).f, "11222333000180")).estado, "invalido");
  assert.equal((await checkCnpj(fake(404, {}).f, "11222333000181")).estado, "invalido");
  for (const s of [403, 429, 500, 503]) {
    assert.equal((await checkCnpj(fake(s, {}).f, "11222333000181")).estado, "indisponivel", String(s));
  }
  assert.equal((await checkCnpj(fake(200, null, { fail: true }).f, "11222333000181")).estado, "indisponivel");
  assert.equal((await checkCnpj(fake(200, {}).f, "12ABC34501DE35")).estado, "invalido", "alfanumérico: ainda não na BrasilAPI");
});
