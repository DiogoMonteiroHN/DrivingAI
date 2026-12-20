// node --experimental-strip-types --test supabase/functions/registo/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Deps, handle } from "./handler.ts";

const perfil = { nome: "Ana", apelido: "Silva", data_nascimento: "1995-01-01", nome_publico: "ana_s" };
const morada = {
  rua: "Rua A",
  numero: "1",
  codigo_postal: "1100148",
  localidade: "Lisboa",
  regiao: "Lisboa",
  pais: "pt",
};

function deps(over: Partial<Deps> = {}, photonCity = "Lisboa") {
  const calls: string[] = [];
  const d: Deps = {
    fetcher: async () => ({
      ok: true,
      status: 200,
      text: async () =>
        JSON.stringify({
          features: [{ properties: { osm_value: "postcode", name: "1100-148", city: photonCity, countrycode: "PT" } }],
        }),
    }),
    allow: async () => true,
    registar: async (p, m) => {
      calls.push(`registar ${p.nome_publico} ${m.codigo_postal} ${m.pais}`);
      return { ok: true };
    },
    marcarValidada: async (id, fonte) => {
      calls.push(`validada ${id} ${fonte}`);
      return true;
    },
    ...over,
  };
  return { d, calls };
}

test("registo completo: morada confirmada e marcada pelo servidor", async () => {
  const { d, calls } = deps();
  const r = await handle("u1", { perfil, morada }, d);
  assert.deepEqual(r, { status: 201, body: { ok: true, morada_validada: true } });
  assert.deepEqual(calls, ["registar ana_s 1100-148 PT", "validada u1 photon"]);
});

test("morada por confirmar: regista mas não marca como validada", async () => {
  const { d, calls } = deps({}, "Porto");
  const r = await handle("u1", { perfil, morada }, d);
  assert.deepEqual(r.body, { ok: true, morada_validada: false });
  assert.deepEqual(calls, ["registar ana_s 1100-148 PT"]);
});

test("recusas: sessão, limite, campos, país fechado, erro da base", async () => {
  assert.equal((await handle(null, { perfil, morada }, deps().d)).status, 401);
  assert.equal((await handle("u1", { perfil, morada }, deps({ allow: async () => false }).d)).status, 429);
  assert.equal((await handle("u1", "lixo", deps().d)).status, 400);
  assert.equal((await handle("u1", { perfil: { ...perfil, nome_publico: "brunо" }, morada }, deps().d)).status, 400);
  assert.equal((await handle("u1", { perfil: { ...perfil, nome: 42 }, morada }, deps().d)).status, 400);
  assert.equal((await handle("u1", { perfil, morada: { ...morada, rua: "x".repeat(500) } }, deps().d)).status, 400);
  const gb = await handle("u1", { perfil, morada: { ...morada, pais: "GB", codigo_postal: "SW1A 1AA" } }, deps().d);
  assert.deepEqual(gb, { status: 400, body: { ok: false, erro: "país não disponível" } });
  const dup = deps({ registar: async () => ({ ok: false, erro: "esta conta já está registada" }) });
  assert.deepEqual((await handle("u1", { perfil, morada }, dup.d)).status, 409);
  assert.deepEqual(dup.calls, [], "não marca a morada se o registo falhou");
});

test("morada mudada entretanto: não fica validada", async () => {
  const { d } = deps({ marcarValidada: async () => false });
  assert.deepEqual(await handle("u1", { perfil, morada }, d), { status: 201, body: { ok: true, morada_validada: false } });
});

test("falha ao marcar a morada: a conta fica, com a morada por confirmar", async () => {
  const { d } = deps({
    marcarValidada: async () => {
      throw new Error("rede");
    },
  });
  assert.deepEqual(await handle("u1", { perfil, morada }, d), { status: 201, body: { ok: true, morada_validada: false } });
});

test("número e região opcionais (moradas rurais; países sem região), o resto obrigatório", async () => {
  const { numero: _n, regiao: _r, ...semNumeroNemRegiao } = morada;
  const { d, calls } = deps();
  const r = await handle("u1", { perfil, morada: semNumeroNemRegiao }, d);
  assert.equal(r.status, 201, JSON.stringify(r.body));
  assert.ok(calls.some((c) => c.startsWith("registar")));
  const { rua: _rua, ...semRua } = morada;
  assert.equal((await handle("u1", { perfil, morada: semRua }, deps().d)).status, 400, "a rua continua obrigatória");
  assert.equal((await handle("u1", { perfil, morada: { ...morada, numero: "x".repeat(21) } }, deps().d)).status, 400);
});

test("no Brasil o estado continua obrigatório (confere-se com o CEP)", async () => {
  const br = { rua: "Praça da Sé", numero: "1", codigo_postal: "01001-000", localidade: "São Paulo", pais: "BR" };
  const r = await handle("u1", { perfil, morada: br }, deps().d);
  assert.equal(r.status, 400);
  assert.equal(r.body.erro, "campo inválido: regiao");
});

test("idade mínima: 16 anos (no dia de anos já pode)", async () => {
  const { temIdade } = await import("./handler.ts");
  assert.ok(temIdade("2010-06-15", "2026-06-15"), "faz 16 hoje");
  assert.ok(!temIdade("2010-06-16", "2026-06-15"), "ainda tem 15");
  assert.ok(temIdade("1990-01-01", "2026-12-20"));
  assert.ok(!temIdade("2012-02-29", "2026-12-20"));
});

test("menor de 16 não regista (e não consulta os serviços nem gasta o limite)", async () => {
  let consultou = false;
  const { d, calls } = deps({ allow: async () => { consultou = true; return true; } });
  const novo = new Date();
  const nascimento = `${novo.getUTCFullYear() - 15}-01-01`;
  const r = await handle("u1", { perfil: { ...perfil, data_nascimento: nascimento }, morada }, d);
  assert.equal(r.status, 400);
  assert.equal(r.body.erro, "idade mínima");
  assert.ok(!consultou);
  assert.deepEqual(calls, []);
});
