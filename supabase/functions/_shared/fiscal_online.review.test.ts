// Falhas confirmadas na revisão de fiscal_online.ts (passo 2.7). Copiar para
// supabase/functions/_shared/ ao lado de fiscal_online.ts para correr.
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkCnpj, checkVies, type Fetcher } from "./fiscal_online.ts";

function fake(status: number, body: unknown) {
  const urls: string[] = [];
  const f: Fetcher = async (url) => {
    urls.push(url);
    return { ok: status < 400, status, text: async () => JSON.stringify(body) };
  };
  return { f, urls };
}

test("VIES: país com metacaracteres de regex não rebenta (devolve invalido)", async () => {
  const n = fake(200, {});
  assert.deepEqual(await checkVies(n.f, "(", "123456789"), { estado: "invalido" });
  assert.equal(n.urls.length, 0);
});

test("VIES: país malicioso não provoca ReDoS", async () => {
  const t = Date.now();
  await checkVies(fake(200, {}).f, "(A|A)*$", "A".repeat(24) + "!");
  assert.ok(Date.now() - t < 200, `demorou ${Date.now() - t} ms`);
});

test("VIES: GR com prefixo GR no número tira o prefixo", async () => {
  const g = fake(200, { isValid: true, userError: "VALID" });
  await checkVies(g.f, "GR", "GR094014201");
  assert.equal(g.urls[0], "https://ec.europa.eu/taxation_customs/vies/rest-api/ms/EL/vat/094014201");
});

test("VIES: INVALID_INPUT é invalido, não indisponivel", async () => {
  const r = await checkVies(fake(200, { isValid: false, userError: "INVALID_INPUT" }).f, "PT", "123456789");
  assert.equal(r.estado, "invalido");
});

test("BrasilAPI: 200 sem situação cadastral é indisponivel, não invalido", async () => {
  const r = await checkCnpj(fake(200, { razao_social: "X" }).f, "11222333000181");
  assert.equal(r.estado, "indisponivel");
});
