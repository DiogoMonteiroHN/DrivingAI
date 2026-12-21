// Review tests (failing on 67a52d3). Copy next to handler.ts and run:
// node --experimental-strip-types --no-warnings --test supabase/functions/registo/revreg.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Deps, handle } from "./handler.ts";

const perfil = { nome: "Ana", apelido: "Silva", data_nascimento: "1995-01-01", nome_publico: "ana_s" };
const morada = { rua: "Rua A", numero: "1", codigo_postal: "1100148", localidade: "Lisboa", regiao: "Lisboa", pais: "pt" };

function deps(over: Partial<Deps> = {}, fetchBody?: unknown) {
  const calls: unknown[][] = [];
  const d: Deps = {
    fetcher: async () => ({
      ok: true,
      status: 200,
      text: async () =>
        JSON.stringify(
          fetchBody ?? {
            features: [{ properties: { osm_value: "postcode", name: "1100-148", city: "Lisboa", countrycode: "PT" } }],
          },
        ),
    }),
    allow: async () => true,
    registar: async (p, m) => {
      calls.push(["registar", p, m]);
      return { ok: true };
    },
    marcarValidada: async (...args: unknown[]) => {
      calls.push(["validada", ...args]);
    },
    linguaDisponivel: async (c: string) => ["pt-PT", "pt-BR", "es-ES", "en-GB"].includes(c),
    linguaDoPais: async (p: string) => ({ PT: "pt-PT", BR: "pt-BR", ES: "es-ES" } as Record<string, string>)[p] ?? null,
    ...over,
  } as Deps;
  return { d, calls };
}

// should fix: impossible / future dates pass the regex and reach the DB, where they fail
// as a generic 409 "não foi possível registar" (22008 / 23514) instead of a 400 on the field.
for (const dn of ["2001-02-30", "1995-13-01", "2999-01-01", "1899-12-31", "0000-00-00"]) {
  test(`data_nascimento impossível/fora do intervalo é 400 no handler: ${dn}`, async () => {
    const { d, calls } = deps();
    const r = await handle("u1", { perfil: { ...perfil, data_nascimento: dn }, morada }, d);
    assert.equal(r.status, 400);
    assert.deepEqual(r.body, { ok: false, erro: "campo inválido: data_nascimento" });
    assert.equal(calls.length, 0, "não deve chamar registar");
  });
}

// should fix (TOCTOU, confirmed in SQL): marcarValidada only gets userId, so the service-role
// UPDATE ... WHERE user_id = id marks whatever address is in the row at that moment. The user can
// PATCH /rest/v1/addresses between registar and marcarValidada; the reset trigger does not fire
// because the service-role update changes validada_em. marcarValidada must receive the exact
// validated address and only update the row if it still matches.
test("marcarValidada recebe a morada que foi validada (para condicionar o UPDATE)", async () => {
  const { d, calls } = deps();
  await handle("u1", { perfil, morada }, d);
  const v = calls.find((c) => c[0] === "validada");
  assert.ok(v);
  assert.deepEqual(v[3], {
    rua: "Rua A", numero: "1", complemento: undefined, codigo_postal: "1100-148",
    localidade: "Lisboa", regiao: "Lisboa", pais: "PT",
  });
});

// should fix: Brazil — ViaCEP returns the UF, but regiao is never compared, so a CEP from São
// Paulo with regiao "RJ" is stored as validated by ViaCEP.
test("BR: regiao diferente da UF da ViaCEP não fica validada", async () => {
  const { d } = deps({}, { cep: "01001-000", logradouro: "Praça da Sé", localidade: "São Paulo", uf: "SP" });
  const r = await handle("u1", {
    perfil,
    morada: { rua: "Praça da Sé", numero: "1", codigo_postal: "01001-000", localidade: "São Paulo", regiao: "RJ", pais: "BR" },
  }, d);
  assert.notDeepEqual(r.body, { ok: true, morada_validada: true });
});

// nit: an unknown lingua is silently replaced by the DB default pt-PT instead of rejected.
test("lingua desconhecida é recusada (não vira pt-PT em silêncio)", async () => {
  const { d } = deps();
  const r = await handle("u1", { perfil: { ...perfil, lingua: "en" }, morada }, d);
  assert.equal(r.status, 400);
});
