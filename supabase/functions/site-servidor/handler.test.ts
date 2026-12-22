// node --experimental-strip-types --test supabase/functions/site-servidor/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Deps, handle, iguais, verificar } from "./handler.ts";

const SEGREDO = "s".repeat(43);
const H = (c: string) => c.repeat(64);

function deps(over: Partial<Deps> = {}) {
  const chamadas: string[] = [];
  const d: Deps = {
    segredo: SEGREDO,
    configDebrief: async (t) => {
      chamadas.push(`config:${t}`);
      return { chave: "k", modelo: "m" };
    },
    limiteLink: async (a, b, c) => {
      chamadas.push(`limite:${a[0]}${b[0]}${c[0]}`);
      return true;
    },
    linkEnviado: async (e) => {
      chamadas.push(`enviado:${e[0]}`);
    },
    registar2fa: async (u, x) => {
      chamadas.push(`desafio:${u[0]}${x[0]}`);
      return true;
    },
    marcar2fa: async (u, s, x) => {
      chamadas.push(`2fa:${u[0]}${s[0]}${x[0]}`);
      return true;
    },
    ...over,
  };
  return { d, chamadas };
}
const auth = `Bearer ${SEGREDO}`;

test("config-debrief com o segredo certo devolve os dados da base de dados", async () => {
  const { d, chamadas } = deps();
  const r = await handle("POST", auth, { acao: "config-debrief", token: H("a") }, d);
  assert.equal(r.status, 200);
  assert.deepEqual(r.body, { ok: true, dados: { chave: "k", modelo: "m" } });
  assert.deepEqual(chamadas, [`config:${H("a")}`]);
});

test("config-debrief com código errado na base de dados devolve dados null", async () => {
  const { d } = deps({ configDebrief: async () => null });
  const r = await handle("POST", auth, { acao: "config-debrief", token: H("b") }, d);
  assert.deepEqual(r.body, { ok: true, dados: null });
});

test("marcar-2fa valida os ids e devolve se ficou marcada", async () => {
  const { d, chamadas } = deps();
  const id = (c: string) => `${c.repeat(8)}-0000-4000-8000-000000000000`;
  const p = { acao: "marcar-2fa", user: id("1"), session: id("2"), desafio: id("3") };
  const reg = { acao: "registar-2fa", user: id("1"), desafio: id("3") };
  assert.deepEqual((await handle("POST", auth, reg, d)).body, { ok: true, registado: true });
  assert.equal((await handle("POST", auth, { ...reg, desafio: 5 }, d)).status, 400);
  assert.deepEqual((await handle("POST", auth, p, d)).body, { ok: true, marcada: true });
  assert.equal((await handle("POST", auth, { ...p, session: "x" }, d)).status, 400);
  assert.equal((await handle("POST", "Bearer errado", p, d)).status, 401);
  assert.deepEqual(chamadas, ["desafio:13", "2fa:123"]);
  assert.deepEqual((await handle("POST", auth, p, deps({ marcar2fa: async () => false }).d)).body, { ok: true, marcada: false });
});

test("link-enviado conta para o e-mail e valida o hash", async () => {
  const { d, chamadas } = deps();
  assert.equal((await handle("POST", auth, { acao: "link-enviado", email_hash: H("3") }, d)).status, 200);
  assert.equal((await handle("POST", auth, { acao: "link-enviado", email_hash: "rui@exemplo.pt" }, d)).status, 400);
  assert.equal((await handle("POST", "Bearer errado", { acao: "link-enviado", email_hash: H("3") }, d)).status, 401);
  assert.deepEqual(chamadas, ["enviado:3"]);
});

test("limite-link valida os três hashes e devolve o resultado", async () => {
  const { d, chamadas } = deps({ limiteLink: async () => false });
  const r = await handle("POST", auth, { acao: "limite-link", ip_hash: H("1"), par_hash: H("2"), email_hash: H("3") }, d);
  assert.deepEqual(r, { status: 200, body: { ok: true, dentro: false } });
  assert.deepEqual(chamadas, []);
  const x = deps();
  await handle("POST", auth, { acao: "limite-link", ip_hash: H("1"), par_hash: H("2"), email_hash: H("3") }, x.d);
  assert.deepEqual(x.chamadas, ["limite:123"]);
});

test("sem o segredo certo não chega à base de dados", async () => {
  for (const a of [null, "", "Bearer ", `Bearer ${SEGREDO}x`, SEGREDO, `bearer ${SEGREDO}`, `Bearer ${"t".repeat(43)}`]) {
    const { d, chamadas } = deps();
    const r = await handle("POST", a, { acao: "config-debrief", token: H("a") }, d);
    assert.equal(r.status, 401, String(a));
    assert.deepEqual(chamadas, []);
  }
});

test("sem segredo configurado (ou curto) responde 503 e não abre nada", async () => {
  for (const segredo of [null, "", "curto"]) {
    const { d, chamadas } = deps({ segredo });
    const r = await handle("POST", `Bearer ${segredo}`, { acao: "config-debrief", token: H("a") }, d);
    assert.equal(r.status, 503);
    assert.deepEqual(chamadas, []);
  }
});

test("pedidos inválidos: método, corpo, ação, formatos", async () => {
  const { d, chamadas } = deps();
  assert.equal((await handle("GET", auth, null, d)).status, 405);
  for (const corpo of [
    null, [], "x", {}, { acao: "outra" },
    { acao: "config-debrief" }, { acao: "config-debrief", token: H("A") }, { acao: "config-debrief", token: H("a") + "0" },
    { acao: "limite-link", ip_hash: H("1"), par_hash: H("2") },
    { acao: "limite-link", ip_hash: H("1"), par_hash: H("2"), email_hash: "nao-hex".padEnd(64, "x") },
    { acao: "limite-link", ip_hash: 1, par_hash: H("2"), email_hash: H("3") },
  ]) {
    const r = await handle("POST", auth, corpo, d);
    assert.equal(r.status, 400, JSON.stringify(corpo));
  }
  assert.deepEqual(chamadas, []);
});

test("iguais compara textos de qualquer tamanho", async () => {
  assert.equal(await iguais("abc", "abc"), true);
  assert.equal(await iguais("abc", "abd"), false);
  assert.equal(await iguais("abc", "abcd"), false);
  assert.equal(await iguais("", ""), true);
});

test("verificar: recusa antes de ler o corpo; null quando pode seguir", async () => {
  assert.equal(await verificar("POST", auth, SEGREDO), null);
  assert.equal((await verificar("POST", null, SEGREDO))?.status, 401);
  assert.equal((await verificar("GET", auth, SEGREDO))?.status, 405);
  assert.equal((await verificar("POST", auth, null))?.status, 503);
});
