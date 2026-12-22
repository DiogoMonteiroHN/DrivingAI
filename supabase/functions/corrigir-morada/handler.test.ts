// node --experimental-strip-types --test supabase/functions/corrigir-morada/handler.test.ts
// O Photon, o ViaCEP e a base de dados são simulados: nada sai daqui.
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Deps, erroGuardar, handle, type Morada } from "./handler.ts";

const morada = { rua: "Rua Nova", numero: "2", codigo_postal: "1100148", localidade: "Lisboa", regiao: "Lisboa" };

function deps(o: { pais?: string | null; cidade?: string | null; allow?: boolean; jaConfirmada?: boolean } = {}) {
  const feito: string[] = [];
  const gravadas: Morada[] = [];
  const d: Deps = {
    fetcher: async () =>
      o.cidade === null
        ? { ok: false, status: 503, text: async () => "" }
        : {
          ok: true,
          status: 200,
          text: async () => JSON.stringify({ features: [{ properties: { osm_value: "postcode", name: "1100-148", city: o.cidade ?? "Lisboa", countrycode: "PT" } }] }),
        },
    allow: async () => o.allow ?? true,
    paisAtual: async () => (o.pais === undefined ? "PT" : o.pais),
    guardar: async (m) => {
      feito.push("guardar");
      gravadas.push(m);
      return { ok: true, validada: o.jaConfirmada ?? false };
    },
    marcarValidada: async (_id, fonte) => {
      feito.push(`validada ${fonte}`);
      return true;
    },
  };
  return { d, feito, gravadas };
}

test("morada confirmada: grava com o país guardado e marca validada", async () => {
  const { d, feito, gravadas } = deps();
  const r = await handle("u1", { morada }, d);
  assert.deepEqual(r, { status: 200, body: { ok: true, morada_validada: true } });
  assert.deepEqual(feito, ["guardar", "validada photon"]);
  assert.equal(gravadas[0].pais, "PT");
  assert.equal(gravadas[0].codigo_postal, "1100-148", "código postal normalizado como no registo");
});

test("serviço em baixo: grava por confirmar, como o registo", async () => {
  const { d, feito } = deps({ cidade: null });
  const r = await handle("u1", { morada }, d);
  assert.deepEqual(r, { status: 200, body: { ok: true, morada_validada: false } });
  assert.deepEqual(feito, ["guardar"]);
});

test("recusas sem gravar nada", async () => {
  const casos: [unknown, Parameters<typeof deps>[0], number, string][] = [
    [{ morada }, {}, 401, "sessao"],
    [null, {}, 400, "pedido"],
    [{ morada: { ...morada, rua: "" } }, {}, 400, "campo:rua"],
    [{ morada: { ...morada, rua: "x".repeat(161) } }, {}, 400, "campo:rua"],
    [{ morada: { ...morada, localidade: 5 } }, {}, 400, "campo:localidade"],
    [{ morada: { ...morada, pais: "ES" } }, {}, 400, "pais"],
    [{ morada }, { pais: null }, 409, "sem_morada"],
    [{ morada: { ...morada, regiao: undefined } }, { pais: "BR" }, 400, "campo:regiao"],
    [{ morada }, { allow: false }, 429, "muitas"],
    [{ morada: { ...morada, codigo_postal: "abc" } }, {}, 400, "morada:código postal com formato errado"],
  ];
  for (const [corpo, o, status, e] of casos) {
    const { d, feito } = deps(o);
    const r = await handle(status === 401 ? null : "u1", corpo, d);
    assert.equal(r.status, status, `${JSON.stringify(corpo)} → ${JSON.stringify(r)}`);
    if (e) assert.equal(r.body.erro, e);
    assert.deepEqual(feito, [], "nada gravado");
  }
});

test("localidade que não confere no Photon: por confirmar, como no registo", async () => {
  const { d, feito } = deps({ cidade: "Porto" });
  assert.deepEqual(await handle("u1", { morada }, d), { status: 200, body: { ok: true, morada_validada: false } });
  assert.deepEqual(feito, ["guardar"]);
});

test("o país no pedido igual ao guardado passa (sem maiúsculas)", async () => {
  const { d } = deps();
  assert.equal((await handle("u1", { morada: { ...morada, pais: "pt" } }, d)).status, 200);
});

test("guardar sem mudanças uma morada já confirmada: continua confirmada", async () => {
  const { d, feito } = deps({ jaConfirmada: true });
  assert.deepEqual(await handle("u1", { morada }, d), { status: 200, body: { ok: true, morada_validada: true } });
  assert.deepEqual(feito, ["guardar"], "não volta a marcar");
});

test("erros da base de dados ao gravar: região mudada há menos de 30 dias, campo, outro", () => {
  // Mensagem do trigger addresses_limitar_regiao (20261220046000), vem com o código 23514.
  assert.deepEqual(erroGuardar({ code: "23514", message: "regiao_recente: a região só muda uma vez a cada 30 dias" }), { erro: "regiao_recente", status: 409 });
  assert.deepEqual(erroGuardar({ code: "23514", message: "new row violates check constraint" }), { erro: "campo", status: 400 });
  assert.deepEqual(erroGuardar({ code: "22001", message: "value too long" }), { erro: "campo", status: 400 });
  assert.deepEqual(erroGuardar({ code: "42501" }), { erro: "falhou", status: 500 });
  assert.deepEqual(erroGuardar({}), { erro: "falhou", status: 500 });
});

test("a recusa da região passa à página sem marcar a morada validada", async () => {
  const { d, feito } = deps();
  d.guardar = async () => {
    feito.push("guardar");
    return { ok: false, ...erroGuardar({ code: "23514", message: "regiao_recente: x" }) };
  };
  assert.deepEqual(await handle("u1", { morada }, d), { status: 409, body: { ok: false, erro: "regiao_recente" } });
  assert.deepEqual(feito, ["guardar"]);
});
