import assert from "node:assert/strict";
import { test } from "node:test";
import {
  assinar, assinaturaValida, chaveTeste, estadoDoStripe, formulario, lerPrecos, lerSubscricao, planoDoPreco,
  segredoWebhook, urlStripe, localeCheckout,
} from "./stripe.ts";

test("só chaves de teste", () => {
  assert.equal(chaveTeste("sk_test_abcdefghijkl"), "sk_test_abcdefghijkl");
  assert.equal(chaveTeste("rk_test_abcdefghijkl"), "rk_test_abcdefghijkl");
  assert.equal(chaveTeste("sk_live_abcdefghijkl"), null);
  assert.equal(chaveTeste(""), null);
  assert.equal(chaveTeste(undefined), null);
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
