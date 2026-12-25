// node --experimental-strip-types --test web/src/lib/segundo-passo.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { createServerClient } from "@supabase/ssr";
import { faltaSegundoPasso, ondeEntrar, sessaoVerificada } from "./segundo-passo.ts";

process.env.SUPABASE_URL = "https://exemplo.supabase.co";
process.env.SUPABASE_ANON_KEY = "anon";

const TOTP = { id: "f1", factor_type: "totp", status: "verified" };

test("falta o segundo passo só a quem o tem ligado e ainda não o fez nesta sessão", () => {
  assert.equal(faltaSegundoPasso([TOTP], "aal1"), true);
  assert.equal(faltaSegundoPasso([TOTP], "aal2"), false);
  // Sem 2FA, ou só começado a ligar: ninguém fica preso.
  for (const sem of [undefined, null, [], [{ status: "unverified" }]]) {
    assert.equal(faltaSegundoPasso(sem, "aal1"), false, JSON.stringify(sem));
    assert.equal(faltaSegundoPasso(sem, null), false, JSON.stringify(sem));
  }
});

test("na dúvida, falta", () => {
  for (const nivel of [null, undefined, "", "aal3", "AAL2"]) assert.equal(faltaSegundoPasso([TOTP], nivel), true, String(nivel));
  assert.equal(faltaSegundoPasso([{ status: "outro" }], "aal1"), true);
  assert.equal(faltaSegundoPasso([{ status: "unverified" }, TOTP], "aal1"), true);
  assert.equal(faltaSegundoPasso({} as never, "aal1"), true);
  assert.equal(faltaSegundoPasso([null] as never, "aal1"), true);
});

test("para onde vai quem não pode seguir", () => {
  assert.equal(ondeEntrar("pt", null, "/pt/conta/pcs"), "/pt/entrar?seguinte=%2Fpt%2Fconta%2Fpcs");
  assert.equal(ondeEntrar("en", { falta: true } as never, "/en/conta"), "/en/entrar/2fa?seguinte=%2Fen%2Fconta");
});

// ---- Com a biblioteca verdadeira do Supabase e um Auth a fingir ----------------------------------

const b64 = (o: unknown) => Buffer.from(JSON.stringify(o)).toString("base64url");
const jwt = (corpo: Record<string, unknown>) => `${b64({ alg: "HS256", typ: "JWT" })}.${b64({ exp: 4_102_444_800, ...corpo })}.assinatura`;

/** O cliente do site com esta sessão no cookie; `noAuth` é o que o servidor de Auth sabe do piloto
 *  (undefined: não reconhece o token). */
function cliente(sessao: { token: string; user: unknown } | null, noAuth: Record<string, unknown> | undefined) {
  const pedidos: { caminho: string; token: string | null }[] = [];
  const guardado = sessao && {
    access_token: sessao.token, refresh_token: "r", token_type: "bearer", expires_in: 3600, expires_at: 4_102_444_800, user: sessao.user,
  };
  // O mesmo servidor a fingir para o cliente dos cookies e para o do token confirmado.
  globalThis.fetch = async (url, opcoes) => {
    pedidos.push({ caminho: new URL(String(url)).pathname, token: new Headers(opcoes?.headers).get("authorization") });
    return noAuth
      ? Response.json(noAuth)
      : Response.json({ code: 403, error_code: "session_not_found", msg: "Session not found" }, { status: 403 });
  };
  const supabase = createServerClient("https://exemplo.supabase.co", "anon", {
    cookies: {
      getAll: () => (guardado ? [{ name: "sb-exemplo-auth-token", value: `base64-${b64(guardado)}` }] : []),
      setAll: () => {},
    },
    global: { fetch: (url, opcoes) => fetch(url, opcoes) },
  });
  /** A sessão guardada passa a ser outra, a meio do pedido. */
  const trocarSessao = (token: string) => {
    if (guardado) guardado.access_token = token;
  };
  return { supabase, pedidos, trocarSessao };
}

const PILOTO = { id: "p1", aud: "authenticated" };

test("cookie sem os fatores: o segundo passo é pedido na mesma", async () => {
  const token = jwt({ sub: "p1", aal: "aal1" });
  const { supabase, pedidos } = cliente({ token, user: { ...PILOTO, factors: [] } }, { ...PILOTO, factors: [TOTP] });
  const s = await sessaoVerificada(supabase);
  assert.deepEqual([s?.user.id, s?.nivel, s?.falta, s?.token], ["p1", "aal1", true, token]);
  // Um só pedido ao Auth, com o token de que se leu o nível.
  assert.deepEqual(pedidos, [{ caminho: "/auth/v1/user", token: `Bearer ${token}` }]);
  // O que o site usava antes acredita no cookie (se um dia deixar de ser assim, este teste avisa).
  const { data } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  assert.deepEqual([data?.currentLevel, data?.nextLevel], ["aal1", "aal1"]);
});

test("o utilizador do cookie não conta para nada", async () => {
  const { supabase } = cliente({ token: jwt({ sub: "p1", aal: "aal1" }), user: { id: "outro", factors: [TOTP] } }, PILOTO);
  const s = await sessaoVerificada(supabase);
  assert.deepEqual([s?.user.id, s?.falta], ["p1", false]);
});

test("com os dois passos feitos, ou sem 2FA, segue", async () => {
  const feito = cliente({ token: jwt({ sub: "p1", aal: "aal2" }), user: PILOTO }, { ...PILOTO, factors: [TOTP] });
  assert.deepEqual(await sessaoVerificada(feito.supabase).then((s) => [s?.nivel, s?.falta]), ["aal2", false]);
  // O Auth nem manda `factors` a quem não tem nenhum.
  const sem = cliente({ token: jwt({ sub: "p1", aal: "aal1" }), user: PILOTO }, PILOTO);
  assert.deepEqual(await sessaoVerificada(sem.supabase).then((s) => [s?.nivel, s?.falta]), ["aal1", false]);
});

test("token sem nível: a quem tem 2FA pede-se o código", async () => {
  const { supabase } = cliente({ token: jwt({ sub: "p1" }), user: PILOTO }, { ...PILOTO, factors: [TOTP] });
  assert.deepEqual(await sessaoVerificada(supabase).then((s) => [s?.nivel, s?.falta]), [null, true]);
});

test("sem sessão, ou com uma que o Auth não reconhece: null", async () => {
  const fora = cliente(null, PILOTO);
  assert.equal(await sessaoVerificada(fora.supabase), null);
  assert.equal(fora.pedidos.length, 0);
  const falsa = cliente({ token: jwt({ sub: "p1", aal: "aal2" }), user: PILOTO }, undefined);
  assert.equal(await sessaoVerificada(falsa.supabase), null);
});

test("depois de confirmada, só se fala em nome do token confirmado", async () => {
  const token = jwt({ sub: "p1", aal: "aal2" });
  const { supabase, pedidos, trocarSessao } = cliente({ token, user: PILOTO }, PILOTO);
  const s = await sessaoVerificada(supabase);
  assert.ok(s);
  pedidos.length = 0;
  trocarSessao(jwt({ sub: "outro", aal: "aal1" }));
  await s.supabase.from("profiles").select("id");
  await s.supabase.rpc("minha_equipa");
  await s.supabase.storage.from("laps").download("p1/x/1.zst");
  assert.deepEqual(pedidos, [
    { caminho: "/rest/v1/profiles", token: `Bearer ${token}` },
    { caminho: "/rest/v1/rpc/minha_equipa", token: `Bearer ${token}` },
    { caminho: "/storage/v1/object/laps/p1/x/1.zst", token: `Bearer ${token}` },
  ]);
  assert.equal(s.supabase.tokenConfirmado, token);
  // Este cliente nem sabe de sessões: quem lhe pedir uma (ou a quiser renovar) dá por isso logo.
  assert.throws(() => s.supabase.auth.getSession());
});
