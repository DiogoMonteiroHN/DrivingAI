import { test } from "node:test";
import assert from "node:assert/strict";
import { configDebriefServidor, configSiteServidor, limiteLinkServidor, linkEnviadoServidor, marcar2faServidor, registar2faServidor, sessaoDoToken } from "./site-servidor.ts";

const SEGREDO = "x".repeat(43);
const ENV = { SUPABASE_URL: "https://abc.supabase.co/", SUPABASE_ANON_KEY: "anon", SITE_SERVIDOR_TOKEN: SEGREDO };
const H = { ip_hash: "1".repeat(64), par_hash: "2".repeat(64), email_hash: "3".repeat(64) };

function falso(status: number, corpo: unknown) {
  const pedidos: { url: string; init: RequestInit }[] = [];
  const f = (async (url: string, init: RequestInit) => {
    pedidos.push({ url, init });
    return new Response(JSON.stringify(corpo), { status });
  }) as unknown as typeof fetch;
  return { f, pedidos };
}

test("sem SITE_SERVIDOR_TOKEN (ou curto) dá null e não há pedido", async () => {
  for (const env of [{ ...ENV, SITE_SERVIDOR_TOKEN: undefined }, { ...ENV, SITE_SERVIDOR_TOKEN: "  " }, { ...ENV, SITE_SERVIDOR_TOKEN: "curto" }]) {
    const { f, pedidos } = falso(200, { ok: true, dentro: true });
    assert.equal(await limiteLinkServidor(H, env, f), null);
    assert.equal(await configDebriefServidor("a".repeat(64), env, f), null);
    assert.equal(pedidos.length, 0);
  }
  assert.equal(configSiteServidor({ ...ENV, SUPABASE_URL: "http://abc" }), null);
});

test("limite-link: manda o segredo no Authorization e devolve o resultado", async () => {
  const { f, pedidos } = falso(200, { ok: true, dentro: false });
  assert.deepEqual(await limiteLinkServidor(H, ENV, f), { valor: false });
  assert.equal(pedidos[0].url, "https://abc.supabase.co/functions/v1/site-servidor");
  const h = pedidos[0].init.headers as Record<string, string>;
  assert.equal(h.Authorization, `Bearer ${SEGREDO}`);
  assert.deepEqual(JSON.parse(String(pedidos[0].init.body)), { acao: "limite-link", ...H });
});

test("config-debrief: dados ou null (código errado)", async () => {
  assert.deepEqual(await configDebriefServidor("a".repeat(64), ENV, falso(200, { ok: true, dados: { chave: "k" } }).f), { valor: { chave: "k" } });
  assert.deepEqual(await configDebriefServidor("a".repeat(64), ENV, falso(200, { ok: true, dados: null }).f), { valor: null });
});

test("função recusa ou falha: null (quem chama trata como indisponível)", async () => {
  for (const [s, c] of [[401, { ok: false }], [503, { ok: false }], [502, null], [200, { ok: false }], [200, { ok: true }]] as const) {
    assert.equal(await limiteLinkServidor(H, ENV, falso(s, c).f), null, `${s}`);
  }
  const rebenta = (async () => { throw new Error("rede"); }) as unknown as typeof fetch;
  assert.equal(await configDebriefServidor("a".repeat(64), ENV, rebenta), null);
});

test("link-enviado: manda só o hash do e-mail; false se falhar", async () => {
  const { f, pedidos } = falso(200, { ok: true });
  assert.equal(await linkEnviadoServidor("c".repeat(64), ENV, f), true);
  assert.deepEqual(JSON.parse(String(pedidos[0].init.body)), { acao: "link-enviado", email_hash: "c".repeat(64) });
  assert.equal(await linkEnviadoServidor("c".repeat(64), ENV, falso(502, { ok: false }).f), false);
});

test("marcar-2fa: só true quando a função diz que marcou", async () => {
  const d = { user: "u", session: "s", desafio: "d" };
  assert.equal(await marcar2faServidor(d, ENV, falso(200, { ok: true, marcada: true }).f), true);
  assert.equal(await marcar2faServidor(d, ENV, falso(200, { ok: true, marcada: false }).f), false);
  assert.equal(await marcar2faServidor(d, ENV, falso(502, { ok: false }).f), false);
});

test("registar-2fa: só true quando a função diz que registou", async () => {
  assert.equal(await registar2faServidor({ user: "u", desafio: "d" }, ENV, falso(200, { ok: true, registado: true }).f), true);
  assert.equal(await registar2faServidor({ user: "u", desafio: "d" }, ENV, falso(400, { ok: false }).f), false);
});

test("id da sessão lido do token; lixo dá null", () => {
  const t = (o: unknown) => `a.${Buffer.from(JSON.stringify(o)).toString("base64url")}.b`;
  const id = "11111111-0000-4000-8000-000000000000";
  assert.equal(sessaoDoToken(t({ session_id: id })), id);
  for (const x of ["", "a.b.c", t({}), t({ session_id: "x" })]) assert.equal(sessaoDoToken(x), null);
});
