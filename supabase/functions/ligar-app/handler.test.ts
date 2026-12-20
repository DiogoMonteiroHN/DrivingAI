// node --experimental-strip-types --test supabase/functions/ligar-app/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { ALFABETO, codigoCurto, type Deps, handle } from "./handler.ts";

function deps(over: Partial<Deps> = {}) {
  const criados: [string, string, string | null][] = [];
  const entregues: [string, string][] = [];
  let n = 0;
  const d: Deps = {
    aleatorio: (k) => Uint8Array.from({ length: k }, () => (n++ * 37) & 255),
    sha256Hex: async (s) => createHash("sha256").update(s).digest("hex"),
    criar: async (h, c, v) => (criados.push([h, c, v]), "ok"),
    levantar: async () => ({ estado: "pendente", piloto: null }),
    sessao: async () => ({ access_token: "a", refresh_token: "r", expires_in: 3600, session_id: "s1" }),
    entregar: async (h, s) => (entregues.push([h, s]), true),
    ...over,
  };
  return { d, criados, entregues };
}

test("pedir: código da app nunca vai para a base de dados, só o hash", async () => {
  const { d, criados } = deps();
  const r = await handle({ acao: "pedir", versao: "0.1.0" }, d);
  assert.equal(r.status, 201);
  assert.equal(criados[0][2], "0.1.0");
  const device = r.body.device_code as string;
  assert.match(device, /^[0-9a-f]{64}$/);
  assert.equal(criados[0][0], createHash("sha256").update(device).digest("hex"));
  assert.notEqual(criados[0][0], device);
  assert.match(r.body.user_code as string, /^[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}$/);
  assert.equal(criados[0][1], (r.body.user_code as string).replace("-", ""));
});

test("pedir: código curto repetido tenta outro; 3 falhas → 503; limite → 429", async () => {
  let vezes = 0;
  const um = deps({ criar: async () => (++vezes > 1 ? "ok" : "repetido") });
  assert.equal((await handle({ acao: "pedir" }, um.d)).status, 201);
  assert.equal(vezes, 2);
  const nunca = deps({ criar: async () => "repetido" });
  assert.equal((await handle({ acao: "pedir" }, nunca.d)).status, 503);
  const cheio = deps({ criar: async () => "limite" });
  assert.equal((await handle({ acao: "pedir" }, cheio.d)).status, 429);
  const versaoMa = deps();
  await handle({ acao: "pedir", versao: "<x>" }, versaoMa.d);
  assert.equal(versaoMa.criados[0][2], null);
});

test("o alfabeto tem 32 símbolos sem I, O, 0, 1 e cobre todos os bytes", () => {
  assert.equal(ALFABETO.length, 32);
  assert.doesNotMatch(ALFABETO, /[IO01]/);
  const todos = new Set(codigoCurto(Uint8Array.from({ length: 8 }, (_, i) => i * 33)));
  assert.ok(todos.size > 1);
  for (let b = 0; b < 256; b++) assert.ok(ALFABETO.includes(codigoCurto(Uint8Array.of(b, b, b, b, b, b, b, b))[0]));
});

test("verificar: estados", async () => {
  const dc = "ab".repeat(32);
  const casos: [string, number][] = [["pendente", 202], ["devagar", 429], ["expirado", 410], ["outra coisa", 410]];
  for (const [estado, status] of casos) {
    const { d } = deps({ levantar: async () => ({ estado, piloto: null }) });
    assert.equal((await handle({ acao: "verificar", device_code: dc }, d)).status, status, estado);
  }
  const ok = deps({ levantar: async () => ({ estado: "ligado", piloto: "u1" }) });
  const r = await handle({ acao: "verificar", device_code: dc }, ok.d);
  assert.equal(r.status, 200);
  assert.equal(r.body.refresh_token, "r");
  assert.deepEqual(ok.entregues, [[createHash("sha256").update(dc).digest("hex"), "s1"]], "entrega com a sessão");
  // Sessão falhou: 503 e NADA entregue (a app pode tentar outra vez).
  const semSessao = deps({ levantar: async () => ({ estado: "ligado", piloto: "u1" }), sessao: async () => null });
  assert.equal((await handle({ acao: "verificar", device_code: dc }, semSessao.d)).status, 503);
  assert.equal(semSessao.entregues.length, 0);
  // Entrega recusada: nenhum token sai.
  const tarde = deps({ levantar: async () => ({ estado: "ligado", piloto: "u1" }), entregar: async () => false });
  const rt = await handle({ acao: "verificar", device_code: dc }, tarde.d);
  assert.equal(rt.status, 410);
  assert.equal(rt.body.access_token, undefined);
});

test("verificar: o hash é do código que a app mandou", async () => {
  let visto = "";
  const { d } = deps({ levantar: async (h) => ((visto = h), { estado: "pendente", piloto: null }) });
  const dc = "cd".repeat(32);
  await handle({ acao: "verificar", device_code: dc }, d);
  assert.equal(visto, createHash("sha256").update(dc).digest("hex"));
});

test("recusas", async () => {
  const { d } = deps();
  for (const b of [null, [], "x", {}, { acao: "apagar" }, { acao: "verificar" }, { acao: "verificar", device_code: "AB".repeat(32) }, { acao: "verificar", device_code: "ab" }]) {
    assert.equal((await handle(b, d)).status, 400, JSON.stringify(b));
  }
});
