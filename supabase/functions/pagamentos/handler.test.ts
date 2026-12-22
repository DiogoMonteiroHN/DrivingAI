import assert from "node:assert/strict";
import { test } from "node:test";
import { type Deps, handle } from "./handler.ts";

const USER = { id: "00000000-0000-0000-0000-0000000000a1", email: "piloto@exemplo.pt" };

function falso(o: Partial<Deps> = {}) {
  const pedidos: { caminho: string; corpo: URLSearchParams; chave?: string }[] = [];
  let cliente: string | null = null;
  const deps: Deps = {
    configurado: true,
    real: true,
    precos: { pro_mensal: "price_PM", pro_anual: "price_PA", equipa_anual: "price_EA" },
    site: "https://lapsmate.com",
    allow: async () => true,
    podeComprar: async () => ({ estado: "ok", pais: "PT" }),
    lugarPagoEquipa: async () => false,
    pedirLugares: async () => ({ estado: "ok", subscricao: "sub_1", periodo: "mensal", membros: 1 }),
    cancelarPedidoLugares: async () => {},
    fimPedidoLugares: async () => {},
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

test("sem sessão: 401; estado diz se está configurado e em que modo", async () => {
  const f = falso();
  assert.equal((await handle(null, { acao: "estado" }, f.deps)).status, 401);
  assert.deepEqual((await handle(USER, { acao: "estado" }, f.deps)).corpo,
    { ok: true, configurado: true, modo: "real",
      planos: { pro_mensal: true, pro_anual: true, equipa_mensal: false, equipa_anual: true, lugar_mensal: false, lugar_anual: false },
      lugares: { incluidos: 3, max: 20 } });
  const g = falso({ configurado: false });
  assert.equal((await handle(USER, { acao: "estado" }, g.deps)).corpo.configurado, false);
});

test("modo de teste: só um Super Admin com 2FA compra", async () => {
  const pedido = { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" };
  const f = falso({ real: false, eSuperAdmin: async () => false });
  assert.equal((await handle(USER, { acao: "estado" }, f.deps)).corpo.configurado, false);
  assert.deepEqual(await handle(USER, pedido, f.deps), { status: 503, corpo: { ok: false, erro: "em_preparacao" } });
  assert.deepEqual(f.pedidos, []);
  const g = falso({ real: false, eSuperAdmin: async () => true });
  const e = (await handle(USER, { acao: "estado" }, g.deps)).corpo;
  assert.deepEqual([e.configurado, e.modo], [true, "teste"]);
  assert.equal((await handle(USER, pedido, g.deps)).status, 200);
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

// ---------------------------------------------------------------------------------------
// Lugares do Equipa (4.4).
const PRECOS_L = { equipa_mensal: "price_EM", lugar_mensal: "price_LM", lugar_anual: "price_LA" };
const SUB_EQUIPA = (extra: number | null, o: Record<string, unknown> = {}) => ({
  object: "subscription", id: "sub_1", customer: "cus_1", status: "active", metadata: { user_id: USER.id },
  items: { data: [
    { id: "si_plano", price: { id: "price_EM" }, quantity: 1, current_period_end: 1800100000 },
    ...(extra ? [{ id: "si_extra", price: { id: "price_LM" }, quantity: extra, current_period_end: 1800100000 }] : []),
  ] },
  ...o,
});

const VISTO = { valor: 500, moeda: "EUR", impostos: "nd" };
const PRECO_LM = { id: "price_LM", active: true, unit_amount: 500, currency: "eur", recurring: { interval: "month", interval_count: 1 } };

function falsoLugares(sub: unknown, o: Partial<Deps> = {}, resposta = { status: 200, json: {} as unknown }, precoLM: unknown = PRECO_LM) {
  const reg: string[] = [];
  const f = falso({
    precos: PRECOS_L,
    precoStripe: async () => ({ status: 500, json: null }),
    pedirLugares: async (_u, n) => { reg.push(`pedir ${n}`); return { estado: "ok", subscricao: "sub_1", periodo: "mensal", membros: 2 }; },
    cancelarPedidoLugares: async () => { reg.push("cancelar"); },
    fimPedidoLugares: async () => { reg.push("fim"); },
    async stripeGet(caminho) {
      if (caminho === "/v1/prices/price_LM") return { status: 200, json: precoLM };
      reg.push(`GET ${caminho}`);
      return { status: 200, json: sub };
    },
    async stripe(caminho, corpo) { reg.push(`POST ${caminho} ${decodeURIComponent(corpo)}`); return resposta; },
    ...o,
  });
  return { ...f, reg };
}

test("lugares: aumentar cobra já e só conta depois de pago; o plano não muda aqui", async () => {
  // Sem lugares extra ainda: acrescenta o item do lugar.
  const f = falsoLugares(SUB_EQUIPA(null));
  const r = await handle(USER, { acao: "lugares", lugares: 5, ...VISTO }, f.deps);
  assert.deepEqual(r, { status: 200, corpo: { ok: true, mudou: true, pendente: false, lugares: 5 } });
  assert.deepEqual(f.reg, [
    "pedir 5", "GET /v1/subscriptions/sub_1",
    "POST /v1/subscriptions/sub_1 items[0][price]=price_LM&items[0][quantity]=2&proration_behavior=always_invoice&payment_behavior=pending_if_incomplete",
    "cancelar",
  ]);
  // Já com 2 extra: muda a quantidade do item que existe. Pagamento por confirmar: pendente.
  const g = falsoLugares(SUB_EQUIPA(2), {}, { status: 200, json: { pending_update: { expires_at: 1 } } });
  const r2 = await handle(USER, { acao: "lugares", lugares: 8, ...VISTO }, g.deps);
  assert.equal(r2.corpo.pendente, true);
  assert.ok(g.reg.includes("POST /v1/subscriptions/sub_1 items[0][id]=si_extra&items[0][quantity]=5&proration_behavior=always_invoice&payment_behavior=pending_if_incomplete"));
});

test("lugares: aumentar só com o preço que o dono viu e um preço válido no Stripe", async () => {
  for (const visto of [{}, { ...VISTO, valor: 400 }, { ...VISTO, valor: "500" }, { ...VISTO, moeda: "BRL" }, { ...VISTO, impostos: "inclusive" }]) {
    const f = falsoLugares(SUB_EQUIPA(null));
    assert.equal((await handle(USER, { acao: "lugares", lugares: 5, ...visto }, f.deps)).corpo.erro, "preco_mudou");
    assert.ok(!f.reg.some((x) => x.startsWith("POST")));
    assert.equal(f.reg.at(-1), "cancelar");
  }
  // Para cobrar, o preço lê-se ao Stripe (não o guardado para mostrar): desativado, não cobra.
  const g = falsoLugares(SUB_EQUIPA(null), {}, undefined, { ...PRECO_LM, active: false });
  assert.equal((await handle(USER, { acao: "lugares", lugares: 5, ...VISTO }, g.deps)).corpo.erro, "em_preparacao");
  assert.ok(!g.reg.some((x) => x.startsWith("POST")));
  // Reduzir não precisa do preço.
  const h = falsoLugares(SUB_EQUIPA(2), {}, undefined, null);
  assert.equal((await handle(USER, { acao: "lugares", lugares: 4 }, h.deps)).status, 200);
  // No período de teste não se aumenta (reduzir sim).
  const k = falsoLugares(SUB_EQUIPA(2, { status: "trialing" }));
  assert.equal((await handle(USER, { acao: "lugares", lugares: 6, ...VISTO }, k.deps)).corpo.erro, "em_teste");
  assert.ok(!k.reg.some((x) => x.startsWith("POST")));
  const m = falsoLugares(SUB_EQUIPA(2, { status: "trialing" }));
  assert.equal((await handle(USER, { acao: "lugares", lugares: 4 }, m.deps)).status, 200);
});

test("lugares: reduzir sem crédito; para 3 tira o item; o trinco das entradas fica até ao webhook", async () => {
  const f = falsoLugares(SUB_EQUIPA(4));
  assert.equal((await handle(USER, { acao: "lugares", lugares: 4 }, f.deps)).status, 200);
  assert.deepEqual(f.reg.slice(2), ["POST /v1/subscriptions/sub_1 items[0][id]=si_extra&items[0][quantity]=1&proration_behavior=none", "fim"]);
  const g = falsoLugares(SUB_EQUIPA(4));
  await handle(USER, { acao: "lugares", lugares: 3 }, g.deps);
  assert.deepEqual(g.reg.slice(2), ["POST /v1/subscriptions/sub_1 items[0][id]=si_extra&items[0][deleted]=true&proration_behavior=none", "fim"]);
});

test("lugares: abaixo dos membros atuais, sem plano ou com pagamento em falta, nada vai ao Stripe", async () => {
  for (const [estado, membros] of [["membros", 4], ["sem_plano", 0], ["pagamento", 0], ["em_curso", 0]] as const) {
    const f = falsoLugares(SUB_EQUIPA(2), {
      pedirLugares: async () => ({ estado, subscricao: null, periodo: null, membros }),
    });
    const r = await handle(USER, { acao: "lugares", lugares: 3 }, f.deps);
    assert.equal(r.status, 409);
    assert.equal(r.corpo.erro, estado);
    if (estado === "membros") assert.equal(r.corpo.membros, 4);
    assert.ok(!f.reg.some((x) => x.startsWith("GET") || x.startsWith("POST")));
  }
});

test("lugares: pedido fora dos limites ou sem preço do lugar: recusado sem tocar em nada", async () => {
  for (const n of [2, 21, 4.5, "5", null]) {
    const f = falsoLugares(SUB_EQUIPA(null));
    assert.equal((await handle(USER, { acao: "lugares", lugares: n }, f.deps)).corpo.erro, "lugares");
    assert.deepEqual(f.reg, []);
  }
  const g = falsoLugares(SUB_EQUIPA(null), { precos: { equipa_mensal: "price_EM" } });
  assert.equal((await handle(USER, { acao: "lugares", lugares: 5 }, g.deps)).corpo.erro, "em_preparacao");
  assert.deepEqual(g.reg, []);
  const h = falsoLugares(SUB_EQUIPA(null), { configurado: false });
  assert.equal((await handle(USER, { acao: "lugares", lugares: 5 }, h.deps)).corpo.erro, "em_preparacao");
  assert.deepEqual(h.reg, []);
  // Só o preço do outro período: o pedido passa a base de dados mas não vai ao Stripe.
  const k = falsoLugares(SUB_EQUIPA(null), { precos: { equipa_mensal: "price_EM", lugar_anual: "price_LA" } });
  assert.equal((await handle(USER, { acao: "lugares", lugares: 5 }, k.deps)).corpo.erro, "em_preparacao");
  assert.deepEqual(k.reg, ["pedir 5", "cancelar"]);
  assert.equal((await handle(null, { acao: "lugares", lugares: 5 }, falsoLugares(null).deps)).status, 401);
});

test("lugares: a subscrição no Stripe tem de ser a do piloto, ativa, do Equipa e sem mudança por pagar", async () => {
  const casos: unknown[] = [
    SUB_EQUIPA(null, { metadata: { user_id: "00000000-0000-0000-0000-0000000000b2" } }),
    SUB_EQUIPA(null, { status: "past_due" }),
    SUB_EQUIPA(null, { id: "sub_outra" }),
    { ...SUB_EQUIPA(null), items: { data: [{ id: "si_p", price: { id: "price_PM" }, quantity: 1 }] } },
    { ...SUB_EQUIPA(null), items: { data: [{ id: "si_p", price: { id: "price_EM" }, quantity: 1 }, { id: "si_x", price: { id: "price_LA" }, quantity: 1 }] } },
    null,
  ];
  for (const sub of casos) {
    const f = falsoLugares(sub);
    const r = await handle(USER, { acao: "lugares", lugares: 5 }, f.deps);
    assert.equal(r.corpo.erro, "subscricao");
    assert.ok(!f.reg.some((x) => x.startsWith("POST")));
    assert.equal(f.reg.at(-1), "cancelar");
  }
  const p = falsoLugares(SUB_EQUIPA(2, { pending_update: { expires_at: 1 } }));
  assert.equal((await handle(USER, { acao: "lugares", lugares: 6 }, p.deps)).corpo.erro, "pendente");
  assert.ok(!p.reg.some((x) => x.startsWith("POST")));
});

test("lugares: o mesmo número não muda nada; falha ou cartão recusado no Stripe desfaz o trinco", async () => {
  const f = falsoLugares(SUB_EQUIPA(2));
  assert.deepEqual((await handle(USER, { acao: "lugares", lugares: 5 }, f.deps)).corpo, { ok: true, mudou: false, lugares: 5 });
  assert.deepEqual(f.reg, ["pedir 5", "GET /v1/subscriptions/sub_1", "cancelar"]);
  // Recusa certa do Stripe (402, 4xx): desfaz o limite de entrada. 5xx: não se sabe se aplicou,
  // o limite fica e larga-se só o pedido.
  for (const [status, erro, fim] of [[402, "cartao", "cancelar"], [400, "stripe", "cancelar"], [500, "stripe", "fim"]] as const) {
    const g = falsoLugares(SUB_EQUIPA(2), {}, { status, json: {} });
    assert.equal((await handle(USER, { acao: "lugares", lugares: 3 }, g.deps)).corpo.erro, erro);
    assert.equal(g.reg.at(-1), fim);
  }
  // Exceção a meio (ex.: tempo esgotado no POST): larga só o pedido; a exceção segue (500).
  const h = falsoLugares(SUB_EQUIPA(2), { async stripe() { throw new Error("rede"); } });
  await assert.rejects(handle(USER, { acao: "lugares", lugares: 3 }, h.deps));
  assert.equal(h.reg.at(-1), "fim");
});

test("preço do lugar: só o que está ativo no Stripe, com o intervalo certo; sem chave, em preparação", async () => {
  const precos: Record<string, unknown> = {
    price_LM: { id: "price_LM", active: true, unit_amount: 500, currency: "eur", tax_behavior: "inclusive", recurring: { interval: "month", interval_count: 1 } },
    // Intervalo trocado: não se mostra (o Stripe nem o juntaria à subscrição).
    price_LA: { id: "price_LA", active: true, unit_amount: 5000, currency: "eur", recurring: { interval: "month", interval_count: 1 } },
  };
  const f = falso({ precos: PRECOS_L, async stripeGet(c) { return { status: 200, json: precos[c.split("/").at(-1)!] }; } });
  assert.deepEqual((await handle(USER, { acao: "precoLugar" }, f.deps)).corpo,
    { ok: true, precos: { mensal: { valor: 500, moeda: "EUR", impostos: "inclusive" } } });
  precos.price_LM = { ...precos.price_LM as object, active: false };
  assert.deepEqual((await handle(USER, { acao: "precoLugar" }, f.deps)).corpo, { ok: true, precos: {} });
  assert.equal((await handle(USER, { acao: "precoLugar" }, falso({ configurado: false }).deps)).status, 503);
  assert.equal((await handle(null, { acao: "precoLugar" }, f.deps)).status, 401);
});

test("lugares: quem comprou a um preço antigo vê e paga esse preço, também nos que acrescenta", async () => {
  const novos = { equipa_mensal: "price_EM", lugar_mensal: "price_L2" };
  const lerPrecos = async () => ({ precos: novos, antigos: { price_LM: "lugar_mensal" as const } });
  const L2 = { ...PRECO_LM, id: "price_L2", unit_amount: 900 };
  const base = (sub: unknown) => {
    const f = falsoLugares(sub, { lerPrecos, precoStripe: undefined, subscricaoEquipa: async () => "sub_1" });
    const get = f.deps.stripeGet;
    f.deps.stripeGet = async (c) => (c === "/v1/prices/price_L2" ? { status: 200, json: L2 } : await get(c));
    return f;
  };
  // Tem lugares a 5 €: vê 5 € e paga 5 €, no mesmo item.
  const f = base(SUB_EQUIPA(2));
  assert.deepEqual((await handle(USER, { acao: "precoLugar" }, f.deps)).corpo.precos, { mensal: { valor: 500, moeda: "EUR", impostos: "nd" } });
  assert.equal((await handle(USER, { acao: "lugares", lugares: 6, ...VISTO, valor: 900 }, f.deps)).corpo.erro, "preco_mudou");
  assert.equal((await handle(USER, { acao: "lugares", lugares: 6, ...VISTO }, f.deps)).status, 200);
  assert.ok(f.reg.some((x) => x.startsWith("POST /v1/subscriptions/sub_1 items[0][id]=si_extra&items[0][quantity]=3&")));
  // Sem lugares: vê e paga o preço novo.
  const g = base(SUB_EQUIPA(null));
  assert.deepEqual((await handle(USER, { acao: "precoLugar" }, g.deps)).corpo.precos, { mensal: { valor: 900, moeda: "EUR", impostos: "nd" } });
  assert.equal((await handle(USER, { acao: "lugares", lugares: 4, ...VISTO, valor: 900 }, g.deps)).status, 200);
  assert.ok(g.reg.some((x) => x.startsWith("POST /v1/subscriptions/sub_1 items[0][price]=price_L2&items[0][quantity]=1&")));
  // A subscrição é de outra conta: não se usa o preço dela.
  const h = base(SUB_EQUIPA(2, { metadata: { user_id: "00000000-0000-0000-0000-0000000000b2" } }));
  assert.deepEqual((await handle(USER, { acao: "precoLugar" }, h.deps)).corpo.precos, { mensal: { valor: 900, moeda: "EUR", impostos: "nd" } });
});

const PRECO_ATUAL = {
  id: "price_PM", active: true, unit_amount: 1399, currency: "eur", tax_behavior: "inclusive",
  recurring: { interval: "month", interval_count: 1 }, product: { id: "prod_PRO", active: true },
};

function falsoAdmin(o: Partial<Deps> = {}, admin = true) {
  const registados: unknown[][] = [];
  const f = falso({
    eSuperAdmin: async () => admin,
    registarPreco: async (...a) => { registados.push(a); return true; },
    precos: {},
    lerPrecos: async () => ({ precos: { pro_mensal: "price_PM" }, antigos: {} }),
    async stripeGet(caminho) {
      if (caminho.startsWith("/v1/prices/price_PM")) return { status: 200, json: PRECO_ATUAL };
      if (caminho.startsWith("/v1/products/search")) return { status: 200, json: { data: [] } };
      return { status: 404, json: null };
    },
    async stripe(caminho, corpo) {
      const c = new URLSearchParams(corpo);
      if (caminho === "/v1/products") return { status: 200, json: { id: "prod_NOVO" } };
      if (caminho === "/v1/prices") return { status: 200, json: { id: "price_CRIADO", unit_amount: Number(c.get("unit_amount")) } };
      return { status: 500, json: null };
    },
    ...o,
  });
  return { ...f, registados };
}

test("admin_preco: só o Super Admin com 2FA; valida plano, período e valor", async () => {
  const nao = falsoAdmin({}, false);
  assert.equal((await handle(USER, { acao: "admin_preco", plano: "pro", periodo: "mensal", valor: 1499 }, nao.deps)).status, 403);
  assert.deepEqual(nao.registados, []);
  const f = falsoAdmin();
  for (const mau of [
    { plano: "max", periodo: "mensal", valor: 1499 }, { plano: "pro", periodo: "semanal", valor: 1499 },
    { plano: "pro", periodo: "mensal", valor: 14.99 }, { plano: "pro", periodo: "mensal", valor: 50 },
    { plano: "pro", periodo: "mensal", valor: "1499" },
  ]) {
    assert.equal((await handle(USER, { acao: "admin_preco", ...mau }, f.deps)).status, 400, JSON.stringify(mau));
  }
  assert.deepEqual(f.registados, []);
  const semStripe = falsoAdmin({ configurado: false });
  assert.equal((await handle(USER, { acao: "admin_preco", plano: "pro", periodo: "mensal", valor: 1499 }, semStripe.deps)).status, 503);
});

test("admin_preco: cria o preço no produto do preço atual (IVA incluído) e grava-o", async () => {
  const pedidos: { caminho: string; corpo: URLSearchParams; chave?: string }[] = [];
  const f = falsoAdmin();
  const stripe = f.deps.stripe;
  f.deps.stripe = async (c, corpo, chave) => { pedidos.push({ caminho: c, corpo: new URLSearchParams(corpo), chave }); return await stripe(c, corpo, chave); };
  const r = await handle(USER, { acao: "admin_preco", plano: "pro", periodo: "mensal", valor: 1499 }, f.deps);
  assert.deepEqual(r, { status: 200, corpo: { ok: true, mudou: true } });
  assert.equal(pedidos.length, 1);
  const p = pedidos[0];
  assert.equal(p.caminho, "/v1/prices");
  assert.equal(p.corpo.get("product"), "prod_PRO");
  assert.equal(p.corpo.get("unit_amount"), "1499");
  assert.equal(p.corpo.get("currency"), "eur");
  assert.equal(p.corpo.get("recurring[interval]"), "month");
  assert.equal(p.corpo.get("tax_behavior"), "inclusive");
  assert.equal(p.chave, "lapsmate-preco-pro-mensal-1499-prod_PRO-price_PM");
  assert.deepEqual(f.registados, [[USER.id, "pro", "mensal", 1499, "price_CRIADO", null]]);
});

test("admin_preco: sem preço atual usa (ou cria uma vez) o produto LapsMate do plano; resposta estranha não grava", async () => {
  const f = falsoAdmin();
  const r = await handle(USER, { acao: "admin_preco", plano: "equipa", periodo: "anual", valor: 37900 }, f.deps);
  assert.equal(r.status, 200);
  assert.deepEqual(f.registados, [[USER.id, "equipa", "anual", 37900, "price_CRIADO", null]]);
  // O lugar extra tem o seu próprio produto.
  let nome: string | null = null;
  const l = falsoAdmin();
  const criar = l.deps.stripe;
  l.deps.stripe = async (c, corpo, chave) => { if (c === "/v1/products") nome = new URLSearchParams(corpo).get("name"); return await criar(c, corpo, chave); };
  assert.equal((await handle(USER, { acao: "admin_preco", plano: "lugar", periodo: "mensal", valor: 1190 }, l.deps)).status, 200);
  assert.equal(nome, "LapsMate Equipa: lugar extra");
  assert.deepEqual(l.registados, [[USER.id, "lugar", "mensal", 1190, "price_CRIADO", null]]);
  // O Stripe devolve outro valor: nada se grava.
  const g = falsoAdmin({ async stripe(c) { return c === "/v1/prices" ? { status: 200, json: { id: "price_X", unit_amount: 1 } } : { status: 200, json: { id: "prod_NOVO" } }; } });
  assert.equal((await handle(USER, { acao: "admin_preco", plano: "pro", periodo: "mensal", valor: 1499 }, g.deps)).status, 502);
  assert.deepEqual(g.registados, []);
});

test("checkout usa o preço ativo do Super Admin", async () => {
  const f = falso({ lerPrecos: async () => ({ precos: { pro_mensal: "price_SA" }, antigos: { price_PM: "pro_mensal" } }) });
  const r = await handle(USER, { acao: "checkout", plano: "pro", periodo: "mensal", lang: "pt" }, f.deps);
  assert.equal(r.status, 200);
  const sessao = f.pedidos.find((p) => p.caminho === "/v1/checkout/sessions");
  assert.equal(sessao?.corpo.get("line_items[0][price]"), "price_SA");
  // Sem preço ativo para o anual (o Super Admin não tem e o segredo não conta): em preparação.
  const g = falso({ lerPrecos: async () => ({ precos: {}, antigos: {} }) });
  assert.equal((await handle(USER, { acao: "checkout", plano: "pro", periodo: "anual", lang: "pt" }, g.deps)).status, 503);
});

test("admin_preco: o valor em uso não cria nada no Stripe; o preço dos segredos entra no histórico", async () => {
  // O mesmo valor (1399): não se cria preço; confirma-se só na base de dados.
  const criados: string[] = [];
  const semCriar = { async stripe(c: string) { criados.push(c); return { status: 500, json: null }; } };
  const f = falsoAdmin(semCriar);
  assert.equal((await handle(USER, { acao: "admin_preco", plano: "pro", periodo: "mensal", valor: 1399 }, f.deps)).status, 200);
  assert.deepEqual(criados, []);
  assert.deepEqual(f.registados, [[USER.id, "pro", "mensal", 1399, "price_PM", null]]);
  // O preço atual vem dos segredos: vai com o novo, para ficar no histórico.
  const g = falsoAdmin({ precos: { pro_mensal: "price_PM" } });
  await handle(USER, { acao: "admin_preco", plano: "pro", periodo: "mensal", valor: 1499 }, g.deps);
  assert.deepEqual(g.registados, [[USER.id, "pro", "mensal", 1499, "price_CRIADO", { id: "price_PM", valor: 1399 }]]);
  // Preço dos segredos noutra moeda: não se substitui sem se poder guardar.
  const h = falsoAdmin({ precos: { pro_mensal: "price_PM" }, stripeGet: async () => ({ status: 200, json: { ...PRECO_ATUAL, currency: "usd" } }) });
  assert.equal((await handle(USER, { acao: "admin_preco", plano: "pro", periodo: "mensal", valor: 1499 }, h.deps)).status, 409);
  assert.deepEqual(h.registados, []);
});

test("admin_preco: preço atual de outra conta do Stripe (404) ou produto arquivado não travam; outro erro do Stripe trava", async () => {
  const get = (preco: { status: number; json: unknown }) => async (c: string) =>
    c.startsWith("/v1/prices/") ? preco : { status: 200, json: { data: [{ id: "prod_ACHADO" }] } };
  for (const preco of [{ status: 404, json: null }, { status: 200, json: { ...PRECO_ATUAL, product: { id: "prod_PRO", active: false } } }]) {
    let produto: string | null = null;
    const f = falsoAdmin({
      stripeGet: get(preco),
      async stripe(_c, corpo) { produto = new URLSearchParams(corpo).get("product"); return { status: 200, json: { id: "price_CRIADO", unit_amount: 1399 } }; },
    });
    assert.equal((await handle(USER, { acao: "admin_preco", plano: "pro", periodo: "mensal", valor: 1399 }, f.deps)).status, 200);
    assert.equal(produto, "prod_ACHADO");
    assert.equal(f.registados.length, 1);
  }
  const mau = falsoAdmin({ stripeGet: get({ status: 403, json: { error: { type: "invalid_request_error" } } }) });
  assert.equal((await handle(USER, { acao: "admin_preco", plano: "pro", periodo: "mensal", valor: 1499 }, mau.deps)).status, 502);
  assert.deepEqual(mau.registados, []);
});
