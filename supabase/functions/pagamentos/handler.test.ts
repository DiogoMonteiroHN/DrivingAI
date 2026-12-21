import assert from "node:assert/strict";
import { test } from "node:test";
import { type Deps, handle } from "./handler.ts";

const USER = { id: "00000000-0000-0000-0000-0000000000a1", email: "piloto@exemplo.pt" };

function falso(o: Partial<Deps> = {}) {
  const pedidos: { caminho: string; corpo: URLSearchParams; chave?: string }[] = [];
  let cliente: string | null = null;
  const deps: Deps = {
    configurado: true,
    precos: { pro_mensal: "price_PM", pro_anual: "price_PA", equipa_anual: "price_EA" },
    site: "https://lapsmate.com",
    allow: async () => true,
    podeComprar: async () => ({ estado: "ok", pais: "PT" }),
    lugarPagoEquipa: async () => false,
    cliente: async () => cliente,
    ligarCliente: async (_u, c) => { cliente ??= c; return cliente; },
    async stripe(caminho, corpo, chave) {
      pedidos.push({ caminho, corpo: new URLSearchParams(corpo), chave });
      if (caminho === "/v1/customers") return { status: 200, json: { id: "cus_novo" } };
      if (caminho === "/v1/checkout/sessions") return { status: 200, json: { url: "https://checkout.stripe.com/c/pay/cs_test_1" } };
      return { status: 200, json: { url: "https://billing.stripe.com/p/session/x" } };
    },
    async stripeGet(caminho) {
      pedidos.push({ caminho, corpo: new URLSearchParams(caminho.split("?")[1] ?? "") });
      if (caminho.startsWith("/v1/checkout/sessions")) return { status: 200, json: { data: [{ id: "cs_test_aberta" }] } };
      return { status: 200, json: { data: [] } };
    },
    agora: () => 1_800_000_000_000,
    linguaDoCaminho: async (c) => ({ pt: "pt-PT", br: "pt-BR", es: "es-ES", en: "en-GB" } as Record<string, string>)[c] ?? null,
    ...o,
  };
  return { deps, pedidos };
}

test("sem sessão: 401; estado diz se está configurado e em modo de teste", async () => {
  const f = falso();
  assert.equal((await handle(null, { acao: "estado" }, f.deps)).status, 401);
  assert.deepEqual((await handle(USER, { acao: "estado" }, f.deps)).corpo,
    { ok: true, configurado: true, modo: "teste", planos: { pro_mensal: true, pro_anual: true, equipa_mensal: false, equipa_anual: true } });
  const g = falso({ configurado: false });
  assert.equal((await handle(USER, { acao: "estado" }, g.deps)).corpo.configurado, false);
});

test("sem chave ou sem preço: em preparação, nada vai ao Stripe", async () => {
  const f = falso({ configurado: false });
  assert.deepEqual((await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, f.deps)).corpo, { ok: false, erro: "em_preparacao" });
  const g = falso({ precos: {} });
  assert.equal((await handle(USER, { acao: "checkout", plano: "pro", periodo: "anual", lang: "pt" }, g.deps)).corpo.erro, "em_preparacao");
  assert.deepEqual([...f.pedidos, ...g.pedidos], []);
});

test("checkout: cria o cliente uma vez e a sessão com os dados certos", async () => {
  const f = falso();
  const r = await handle(USER, { acao: "checkout", plano: "pro", periodo: "anual", lang: "br" }, f.deps);
  assert.deepEqual(r, { status: 200, corpo: { ok: true, url: "https://checkout.stripe.com/c/pay/cs_test_1" } });
  const [c, l, a, e, s] = f.pedidos;
  assert.equal(a.corpo.get("status"), "open");
  assert.equal(e.caminho, "/v1/checkout/sessions/cs_test_aberta/expire");
  assert.equal(l.corpo.get("customer"), "cus_novo");
  assert.equal(l.corpo.get("status"), "all");
  assert.equal(c.caminho, "/v1/customers");
  assert.equal(c.chave, `lapsmate-cliente-${USER.id}`);
  assert.equal(c.corpo.get("metadata[user_id]"), USER.id);
  assert.equal(c.corpo.get("address[country]"), "PT");
  assert.equal(s.caminho, "/v1/checkout/sessions");
  assert.equal(s.corpo.get("mode"), "subscription");
  assert.equal(s.corpo.get("customer"), "cus_novo");
  assert.equal(s.corpo.get("line_items[0][price]"), "price_PA");
  assert.equal(s.corpo.get("subscription_data[metadata][user_id]"), USER.id);
  assert.equal(s.corpo.get("automatic_tax[enabled]"), "true");
  assert.equal(s.corpo.get("billing_address_collection"), "required");
  assert.equal(s.corpo.get("locale"), "pt-BR");
  assert.equal(s.corpo.get("success_url"), "https://lapsmate.com/br/conta/plano?pagamento=ok");
  assert.equal(s.corpo.get("expires_at"), String(1_800_000_000 + 1860));
  // Segunda vez: o cliente já existe.
  await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, f.deps);
  assert.equal(f.pedidos.filter((p) => p.caminho === "/v1/customers").length, 1);
});

test("checkout recusado: já tem, país, plano errado, língua, limite", async () => {
  const base = { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" };
  assert.equal((await handle(USER, base, falso({ podeComprar: async () => ({ estado: "ja_tem", pais: "PT" }) }).deps)).status, 409);
  assert.equal((await handle(USER, base, falso({ podeComprar: async () => ({ estado: "pais", pais: "US" }) }).deps)).status, 403);
  assert.equal((await handle(USER, { ...base, plano: "outro" }, falso().deps)).corpo.erro, "plano");
  // Equipa mensal sem preço configurado: em preparação; anual: abre.
  assert.equal((await handle(USER, { ...base, plano: "equipa" }, falso().deps)).corpo.erro, "em_preparacao");
  const eq = falso();
  assert.equal((await handle(USER, { ...base, plano: "equipa", periodo: "anual" }, eq.deps)).status, 200);
  assert.equal(eq.pedidos.find((p) => p.caminho === "/v1/checkout/sessions")?.corpo.get("line_items[0][price]"), "price_EA");
  assert.equal((await handle(USER, { ...base, periodo: "semanal" }, falso().deps)).corpo.erro, "plano");
  assert.equal((await handle(USER, { ...base, lang: "fr" }, falso().deps)).status, 400);
  assert.equal((await handle(USER, base, falso({ allow: async () => false }).deps)).status, 429);
  assert.equal((await handle(USER, { acao: "outra" }, falso().deps)).status, 400);
  // Lugar pago numa equipa: o Pro é recusado antes de ir ao Stripe; o Equipa continua possível.
  const lug = falso({ lugarPagoEquipa: async (id) => id === USER.id });
  assert.deepEqual((await handle(USER, base, lug.deps)), { status: 409, corpo: { ok: false, erro: "lugar_equipa" } });
  assert.deepEqual(lug.pedidos, []);
  assert.equal((await handle(USER, { ...base, plano: "equipa", periodo: "anual" }, lug.deps)).status, 200);
  assert.equal((await handle(USER, null, falso().deps)).status, 400);
});

test("o Stripe diz que o cliente já tem subscrição em curso: não abre outra", async () => {
  const f = falso({ cliente: async () => "cus_1", stripeGet: async () => ({ status: 200, json: { data: [{ status: "incomplete" }] } }) });
  const r = await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, f.deps);
  assert.equal(r.status, 409);
  assert.ok(!f.pedidos.some((p) => p.caminho === "/v1/checkout/sessions"));
  const g = falso({ cliente: async () => "cus_1", stripeGet: async () => ({ status: 200, json: { data: [{ status: "canceled" }] } }) });
  assert.equal((await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, g.deps)).status, 200);
  const h = falso({ cliente: async () => "cus_1", stripeGet: async () => ({ status: 500, json: null }) });
  assert.equal((await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, h.deps)).status, 502);
});

test("endereço devolvido que não é do Stripe: recusado", async () => {
  const f = falso({ stripe: async (c) => c === "/v1/customers" ? { status: 200, json: { id: "cus_1" } } : { status: 200, json: { url: "https://evil.com" } } });
  assert.equal((await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, f.deps)).status, 502);
});

test("portal: só com cliente; devolve o endereço do portal", async () => {
  const f = falso();
  assert.equal((await handle(USER, { acao: "portal", lang: "pt" }, f.deps)).corpo.erro, "sem_cliente");
  const g = falso({ cliente: async () => "cus_1" });
  const r = await handle(USER, { acao: "portal", lang: "en" }, g.deps);
  assert.equal(r.corpo.url, "https://billing.stripe.com/p/session/x");
  assert.equal(g.pedidos[0].corpo.get("customer"), "cus_1");
  assert.equal(g.pedidos[0].corpo.get("return_url"), "https://lapsmate.com/en/conta/plano");
});

test("6.7: a língua do pedido vem do registo (caminho → código) e dá a língua do Stripe", async () => {
  const f = falso({ linguaDoCaminho: async (c) => (c === "fr" ? "fr-FR" : null) });
  const r = await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "fr" }, f.deps);
  assert.equal(r.status, 200);
  const sessao = f.pedidos.find((p) => p.caminho === "/v1/checkout/sessions")!;
  assert.equal(sessao.corpo.get("locale"), "fr");
  assert.equal(sessao.corpo.get("success_url"), "https://lapsmate.com/fr/conta/plano?pagamento=ok");
  // Checkout num caminho que não é uma língua aberta: 400 e nada vai ao Stripe.
  const g = falso({ linguaDoCaminho: async () => null });
  assert.equal((await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, g.deps)).status, 400);
  assert.equal(g.pedidos.length, 0);
  // Caminho mal formado nem chega a perguntar.
  let perguntas = 0;
  const h = falso({ linguaDoCaminho: async () => { perguntas++; return "pt-PT"; } });
  for (const lang of ["PT", "pt/x", "../a", "", 1]) {
    assert.equal((await handle(USER, { acao: "portal", lang }, h.deps)).status, 400);
  }
  assert.equal(perguntas, 0);
});

test("6.7: o portal nunca fica bloqueado pela língua (fechada ou registo sem resposta → auto)", async () => {
  for (const linguaDoCaminho of [async () => null, async () => { throw new Error("bd"); }]) {
    const f = falso({ cliente: async () => "cus_1", linguaDoCaminho });
    const r = await handle(USER, { acao: "portal", lang: "it" }, f.deps);
    assert.equal(r.status, 200);
    assert.equal(f.pedidos[0].corpo.get("locale"), "auto");
    assert.equal(f.pedidos[0].corpo.get("return_url"), "https://lapsmate.com/it/conta/plano");
  }
});

test("6.7: checkout com o registo sem resposta: erro, nada vai ao Stripe", async () => {
  const f = falso({ linguaDoCaminho: async () => { throw new Error("bd"); } });
  await assert.rejects(handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, f.deps));
  assert.equal(f.pedidos.length, 0);
});

test("6.7: língua sem equivalente no Stripe: Checkout em auto e o cliente sem preferência de língua", async () => {
  const f = falso({ linguaDoCaminho: async () => "ga-IE" });
  const r = await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "ga" }, f.deps);
  assert.equal(r.status, 200);
  const cliente = f.pedidos.find((p) => p.caminho === "/v1/customers")!;
  assert.equal(cliente.corpo.has("preferred_locales[0]"), false);
  assert.equal(f.pedidos.find((p) => p.caminho === "/v1/checkout/sessions")!.corpo.get("locale"), "auto");
  // As 4 de sempre continuam a mandar a preferência.
  const g = falso();
  await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "br" }, g.deps);
  assert.equal(g.pedidos.find((p) => p.caminho === "/v1/customers")!.corpo.get("preferred_locales[0]"), "pt-BR");
});

test("6.7: ordem — língua inválida dá 400 antes de 'em preparação'; válida e sem Stripe dá 503", async () => {
  const f = falso({ configurado: false });
  assert.equal((await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "xx" }, f.deps)).status, 400);
  assert.equal((await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, f.deps)).status, 503);
});
