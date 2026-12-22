import assert from "node:assert/strict";
import { test } from "node:test";
import {
  assinar, assinaturaValida, chaveStripe, estadoDoStripe, formulario, juntarPrecos, lerPrecos, lerSubscricao, periodoDoLugar, planoDoPreco, planoDosItens,
  segredoWebhook, urlStripe, localeCheckout,
} from "./stripe.ts";

test("só chaves de teste", () => {
  assert.equal(chaveStripe("sk_test_abcdefghijkl"), "sk_test_abcdefghijkl");
  assert.equal(chaveStripe("rk_test_abcdefghijkl"), "rk_test_abcdefghijkl");
  assert.equal(chaveStripe("sk_live_abcdefghijkl"), "sk_live_abcdefghijkl");
  assert.equal(chaveStripe(""), null);
  assert.equal(chaveStripe(undefined), null);
  assert.equal(segredoWebhook("whsec_abcdefghijkl"), "whsec_abcdefghijkl");
  assert.equal(segredoWebhook("abc"), null);
});

test("preços do ambiente e plano de cada preço", () => {
  const env: Record<string, string> = { STRIPE_PRECO_PRO_MENSAL: "price_A1", STRIPE_PRECO_PRO_ANUAL: "price_B2", STRIPE_PRECO_EQUIPA_MENSAL: "price_E1" };
  const p = lerPrecos((k) => env[k]);
  assert.deepEqual(p, { pro_mensal: "price_A1", pro_anual: "price_B2", equipa_mensal: "price_E1" });
  assert.deepEqual(planoDoPreco("price_E1", p), { plano: "equipa", periodo: "mensal" });
  assert.deepEqual(planoDoPreco("price_B2", p), { plano: "pro", periodo: "anual" });
  assert.equal(planoDoPreco("price_X", p), null);
  assert.equal(planoDoPreco(null, p), null);
  // Preço repetido em dois planos: nenhum dos dois conta.
  const rep = lerPrecos((k) => ({ STRIPE_PRECO_PRO_MENSAL: "price_X", STRIPE_PRECO_EQUIPA_MENSAL: "price_X", STRIPE_PRECO_PRO_ANUAL: "price_Y" } as Record<string, string>)[k]);
  assert.deepEqual(rep, { pro_anual: "price_Y" });
  // Lugar extra do Equipa (4.4): lê-se, e não pode ser o preço de um plano.
  assert.deepEqual(lerPrecos((k) => ({ STRIPE_PRECO_LUGAR_MENSAL: "price_L1", STRIPE_PRECO_LUGAR_ANUAL: "price_L2" } as Record<string, string>)[k]),
    { lugar_mensal: "price_L1", lugar_anual: "price_L2" });
  assert.deepEqual(lerPrecos((k) => ({ STRIPE_PRECO_EQUIPA_MENSAL: "price_L1", STRIPE_PRECO_LUGAR_MENSAL: "price_L1" } as Record<string, string>)[k]), {});
});

test("estados do Stripe", () => {
  assert.equal(estadoDoStripe("active"), "ativa");
  assert.equal(estadoDoStripe("trialing"), "teste");
  assert.equal(estadoDoStripe("past_due"), "pagamento_falhou");
  assert.equal(estadoDoStripe("unpaid"), "pagamento_falhou");
  assert.equal(estadoDoStripe("canceled"), "cancelada");
  assert.equal(estadoDoStripe("incomplete_expired"), "cancelada");
  assert.equal(estadoDoStripe("incomplete"), null);
  assert.equal(estadoDoStripe("outro"), null);
});

const SUB = {
  object: "subscription", id: "sub_123", customer: "cus_9", status: "active", cancel_at_period_end: false,
  metadata: { user_id: "00000000-0000-0000-0000-0000000000a1" },
  items: { data: [{ price: { id: "price_A1" }, quantity: 1, current_period_end: 1800000000 }] },
};

test("lê a subscrição", () => {
  assert.deepEqual(lerSubscricao(SUB), {
    id: "sub_123", cliente: "cus_9", estadoStripe: "active", preco: "price_A1", quantidade: 1,
    itens: [{ id: null, preco: "price_A1", quantidade: 1 }], pendente: false,
    renovaEm: new Date(1800000000 * 1000).toISOString(), cancelarNoFim: false,
    userId: "00000000-0000-0000-0000-0000000000a1", paisCartao: null,
  });
  assert.equal(lerSubscricao({ ...SUB, default_payment_method: { card: { country: "US" } } })?.paisCartao, "US");
  assert.equal(lerSubscricao({ ...SUB, default_payment_method: "pm_1" })?.paisCartao, null);
  assert.equal(lerSubscricao({ ...SUB, id: "x" }), null);
  assert.equal(lerSubscricao({ ...SUB, object: "invoice" }), null);
  assert.equal(lerSubscricao({ ...SUB, customer: { id: "cus_9" } })?.cliente, "cus_9");
  assert.equal(lerSubscricao({ ...SUB, metadata: { user_id: "nao-uuid" } })?.userId, null);
  // Dois itens: não sabemos que plano é.
  assert.equal(lerSubscricao({ ...SUB, items: { data: [SUB.items.data[0], SUB.items.data[0]] } })?.preco, null);
  // ... mas os itens leem-se todos (plano Equipa com lugares extra).
  const dois = lerSubscricao({ ...SUB, pending_update: { expires_at: 1 }, items: { data: [
    { id: "si_A", price: { id: "price_EM" }, quantity: 1, current_period_end: 1800000000 },
    { id: "si_B", price: { id: "price_LM" }, quantity: 2, current_period_end: 1800000000 },
  ] } });
  assert.deepEqual(dois?.itens, [{ id: "si_A", preco: "price_EM", quantidade: 1 }, { id: "si_B", preco: "price_LM", quantidade: 2 }]);
  assert.equal(dois?.pendente, true);
  assert.equal(dois?.renovaEm, new Date(1800000000 * 1000).toISOString());
  // Quantidade em falta conta 0 (nunca se aceita), não 1.
  assert.equal(lerSubscricao({ ...SUB, items: { data: [{ price: { id: "price_A1" } }] } })?.itens[0].quantidade, 0);
  // Itens a mais: forma inesperada.
  assert.equal(lerSubscricao({ ...SUB, items: { data: Array(21).fill(SUB.items.data[0]) } }), null);
});

test("plano pelos itens: Equipa com lugares extra só do mesmo período e dentro do máximo", () => {
  const precos = { pro_mensal: "price_PM", equipa_mensal: "price_EM", equipa_anual: "price_EA",
    lugar_mensal: "price_LM", lugar_anual: "price_LA" };
  const i = (preco: string | null, quantidade = 1, id: string | null = null) => ({ id, preco, quantidade });
  assert.deepEqual(planoDosItens([i("price_PM")], precos), { plano: "pro", periodo: "mensal", lugares: null });
  assert.deepEqual(planoDosItens([i("price_EM")], precos), { plano: "equipa", periodo: "mensal", lugares: 3 });
  assert.deepEqual(planoDosItens([i("price_EM"), i("price_LM", 2)], precos), { plano: "equipa", periodo: "mensal", lugares: 5 });
  assert.deepEqual(planoDosItens([i("price_LA", 17), i("price_EA")], precos), { plano: "equipa", periodo: "anual", lugares: 20 });
  assert.equal(planoDosItens([i("price_EM"), i("price_LM", 18)], precos), null, "acima do máximo");
  assert.equal(planoDosItens([i("price_EM"), i("price_LM", 0)], precos), null, "quantidade 0");
  assert.equal(planoDosItens([i("price_EM"), i("price_LA", 2)], precos), null, "outro período");
  assert.equal(planoDosItens([i("price_PM"), i("price_LM", 2)], precos), null, "lugar extra no Pro");
  assert.equal(planoDosItens([i("price_EM", 2)], precos), null, "plano com quantidade 2");
  assert.equal(planoDosItens([i("price_EM"), i("price_EM")], precos), null, "dois planos");
  assert.equal(planoDosItens([i("price_LM", 2)], precos), null, "só lugares, sem plano");
  assert.equal(planoDosItens([i("price_EM"), i("price_X", 2)], precos), null, "preço que não é nosso");
  assert.equal(planoDosItens([i("price_EM"), i("price_LM"), i("price_LM")], precos), null, "três itens");
  assert.equal(planoDosItens([], precos), null);
  // Sem o preço do lugar configurado, um item de lugar não se reconhece.
  assert.equal(planoDosItens([i("price_EM"), i("price_LM", 2)], { equipa_mensal: "price_EM" }), null);
  // O preço do lugar nunca é um plano.
  assert.equal(planoDoPreco("price_LM", precos), null);
});

test("assinatura do webhook", async () => {
  const corpo = '{"id":"evt_1"}';
  const seg = "whsec_teste123456";
  const t = 1_800_000_000;
  const v = await assinar(corpo, t, seg);
  assert.equal(await assinaturaValida(corpo, `t=${t},v1=${v}`, seg, t + 10), true);
  assert.equal(await assinaturaValida(corpo, `t=${t},v1=${"0".repeat(64)},v1=${v}`, seg, t), true, "várias v1");
  assert.equal(await assinaturaValida(corpo + " ", `t=${t},v1=${v}`, seg, t), false, "corpo mudado");
  assert.equal(await assinaturaValida(corpo, `t=${t},v1=${v}`, "whsec_outro123456", t), false, "outro segredo");
  assert.equal(await assinaturaValida(corpo, `t=${t},v1=${v}`, seg, t + 301), false, "antiga");
  assert.equal(await assinaturaValida(corpo, `v1=${v}`, seg, t), false, "sem t");
  assert.equal(await assinaturaValida(corpo, null, seg, t), false, "sem cabeçalho");
  assert.equal(await assinaturaValida(corpo, `t=${t},v0=${v}`, seg, t), false, "só v0");
});

test("formulário e endereços do Stripe", () => {
  assert.equal(formulario({ "line_items[0][price]": "price_A", "a": 1, "b": null }), "line_items%5B0%5D%5Bprice%5D=price_A&a=1");
  assert.equal(urlStripe("https://checkout.stripe.com/c/pay/cs_test_1"), "https://checkout.stripe.com/c/pay/cs_test_1");
  assert.equal(urlStripe("https://billing.stripe.com/p/session/x"), "https://billing.stripe.com/p/session/x");
  assert.equal(urlStripe("https://evil.com/checkout.stripe.com"), null);
  assert.equal(urlStripe("http://checkout.stripe.com/x"), null);
  assert.equal(urlStripe(5), null);
});

test("língua do Checkout: as 4 de sempre como antes, as outras pela língua, desconhecida em auto", () => {
  // Igual ao mapa antigo por caminho (pt → pt, br → pt-BR, es → es, en → en-GB).
  assert.equal(localeCheckout("pt-PT"), "pt");
  assert.equal(localeCheckout("pt-BR"), "pt-BR");
  assert.equal(localeCheckout("es-ES"), "es");
  assert.equal(localeCheckout("en-GB"), "en-GB");
  assert.equal(localeCheckout("fr-FR"), "fr");
  assert.equal(localeCheckout("fr-CA"), "fr-CA");
  assert.equal(localeCheckout("de-AT"), "de");
  assert.equal(localeCheckout("xx-YY"), "auto");
  assert.equal(localeCheckout("pt"), "auto");
  assert.equal(localeCheckout("constructor"), "auto");
});

test("juntarPrecos: o preço ativo do Super Admin substitui o segredo; antigos continuam reconhecidos", () => {
  const env = { pro_mensal: "price_ENV_PM", pro_anual: "price_ENV_PA", lugar_mensal: "price_LM" };
  const { precos, antigos } = juntarPrecos(env, [
    { plano: "pro", periodo: "mensal", stripe_preco: "price_NOVO", ativo: true },
    { plano: "pro", periodo: "mensal", stripe_preco: "price_VELHO", ativo: false },
    { plano: "equipa", periodo: "anual", stripe_preco: null, ativo: true },
    { plano: "max", periodo: "mensal", stripe_preco: "price_X", ativo: true }, // plano desconhecido: ignorado
    { plano: "pro", periodo: "anual", stripe_preco: "não é código", ativo: false }, // inválido: ignorado
  ]);
  // Equipa anual com linha ativa sem código do Stripe: não se vende.
  assert.equal(precos.equipa_anual, undefined);
  assert.deepEqual(precos, { pro_mensal: "price_NOVO", pro_anual: "price_ENV_PA", lugar_mensal: "price_LM" });
  assert.deepEqual(antigos, { price_ENV_PM: "pro_mensal", price_VELHO: "pro_mensal" });
  // Quem paga um preço antigo continua com o seu plano.
  assert.deepEqual(planoDoPreco("price_VELHO", precos, antigos), { plano: "pro", periodo: "mensal" });
  assert.deepEqual(planoDoPreco("price_ENV_PM", precos, antigos), { plano: "pro", periodo: "mensal" });
  assert.deepEqual(planoDosItens([{ id: "si_1", preco: "price_VELHO", quantidade: 1 }], precos, antigos),
    { plano: "pro", periodo: "mensal", lugares: null });
});

test("lugar extra: preço do Super Admin; quem comprou a um preço antigo continua reconhecido", () => {
  const { precos, antigos } = juntarPrecos({ equipa_mensal: "price_EM", lugar_mensal: "price_ENV_L" }, [
    { plano: "lugar", periodo: "mensal", stripe_preco: "price_L2", ativo: true },
    { plano: "lugar", periodo: "mensal", stripe_preco: "price_L1", ativo: false },
    { plano: "lugar", periodo: "anual", stripe_preco: "price_LA", ativo: true },
  ]);
  assert.deepEqual(precos, { equipa_mensal: "price_EM", lugar_mensal: "price_L2", lugar_anual: "price_LA" });
  assert.deepEqual(antigos, { price_ENV_L: "lugar_mensal", price_L1: "lugar_mensal" });
  const com = (preco: string) => planoDosItens([{ id: "si_1", preco: "price_EM", quantidade: 1 }, { id: "si_2", preco, quantidade: 2 }], precos, antigos);
  for (const p of ["price_L2", "price_L1", "price_ENV_L"]) assert.deepEqual(com(p), { plano: "equipa", periodo: "mensal", lugares: 5 }, p);
  assert.equal(com("price_LA"), null, "de outro período");
  // Um lugar, antigo ou não, nunca é um plano.
  for (const p of ["price_L1", "price_L2"]) assert.equal(planoDoPreco(p, precos, antigos), null);
  assert.equal(planoDosItens([{ id: "si_2", preco: "price_L1", quantidade: 1 }], precos, antigos), null);
  assert.equal(periodoDoLugar("price_L1", precos, antigos), "mensal");
  assert.equal(periodoDoLugar("price_LA", precos, antigos), "anual");
  for (const p of ["price_EM", "constructor", null]) assert.equal(periodoDoLugar(p, precos, antigos), null);
});

test("juntarPrecos: sem linhas fica tudo como nos segredos; um código em dois planos não se usa", () => {
  const env = { pro_mensal: "price_A", equipa_mensal: "price_B" };
  assert.deepEqual(juntarPrecos(env, null), { precos: env, antigos: {} });
  assert.deepEqual(juntarPrecos(env, []), { precos: env, antigos: {} });
  const { precos, antigos } = juntarPrecos(env, [{ plano: "pro", periodo: "anual", stripe_preco: "price_B", ativo: true }]);
  assert.deepEqual(precos, { pro_mensal: "price_A" });
  assert.deepEqual(antigos, {});
  // O mesmo código ativo e também antigo noutro plano: não se usa.
  const x = juntarPrecos({}, [
    { plano: "pro", periodo: "mensal", stripe_preco: "price_C", ativo: true },
    { plano: "equipa", periodo: "mensal", stripe_preco: "price_C", ativo: false },
  ]);
  assert.deepEqual(x, { precos: {}, antigos: {} });
});
