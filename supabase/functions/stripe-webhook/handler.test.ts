import assert from "node:assert/strict";
import { test } from "node:test";
import { assinar } from "../_shared/stripe.ts";
import { type Deps, handle } from "./handler.ts";

const SEG = "whsec_teste123456";
const AGORA = 1_800_000_000_000;
const USER = "00000000-0000-0000-0000-0000000000a1";
const SUB = (status = "active", preco = "price_PM") => ({
  object: "subscription", id: "sub_1", customer: "cus_1", status, cancel_at_period_end: false,
  metadata: { user_id: USER }, items: { data: [{ price: { id: preco }, quantity: 1, current_period_end: 1800100000 }] },
});

function falso(sub: unknown = SUB(), vendavel = true) {
  const chamadas: string[] = [];
  const aplicadas: Record<string, unknown>[] = [];
  const eventos = new Set<string>();
  const deps: Deps = {
    segredo: SEG,
    real: false,
    precos: { pro_mensal: "price_PM" },
    agora: () => AGORA,
    async buscarSubscricao(id) { chamadas.push(`buscar ${id}`); return sub; },
    async cancelarSubscricao(id) { chamadas.push(`cancelar ${id}`); },
    async paisVendavel(p) { chamadas.push(`pais ${p}`); return vendavel; },
    async aplicar(a) {
      if (eventos.has(a.evento)) return "repetido";
      eventos.add(a.evento);
      aplicadas.push(a);
      return "aplicado";
    },
    async registarEvento(id, _t, r) { chamadas.push(`registar ${r}`); if (eventos.has(id)) return false; eventos.add(id); return true; },
    async anomalia(_e, _u, motivo) { chamadas.push(`anomalia ${motivo}`); },
  };
  return { deps, chamadas, aplicadas };
}

async function pedido(ev: unknown, t = AGORA / 1000, seg = SEG) {
  const corpo = JSON.stringify(ev);
  return { corpo, assinatura: `t=${t},v1=${await assinar(corpo, t, seg)}` };
}

const EV = (tipo: string, object: unknown, id = "evt_1") => ({ id, type: tipo, data: { object } });

test("assinatura inválida, antiga ou de outro segredo: 400 e nada muda", async () => {
  const f = falso();
  const p = await pedido(EV("customer.subscription.updated", SUB()));
  assert.equal((await handle(p.corpo, "t=1,v1=" + "0".repeat(64), f.deps)).status, 400);
  assert.equal((await handle(p.corpo + " ", p.assinatura, f.deps)).status, 400);
  const velha = await pedido(EV("customer.subscription.updated", SUB()), AGORA / 1000 - 600);
  assert.equal((await handle(velha.corpo, velha.assinatura, f.deps)).status, 400);
  const outro = await pedido(EV("customer.subscription.updated", SUB()), AGORA / 1000, "whsec_outro12345");
  assert.equal((await handle(outro.corpo, outro.assinatura, f.deps)).status, 400);
  assert.equal((await handle(p.corpo, null, f.deps)).status, 400);
  assert.deepEqual(f.chamadas, []);
  assert.deepEqual(f.aplicadas, []);
});

test("subscrição: volta a ler ao Stripe e aplica o estado lido (não o do evento)", async () => {
  // O evento diz "canceled", mas o Stripe diz agora "active": vale o que se lê.
  const f = falso(SUB("active"));
  const p = await pedido(EV("customer.subscription.updated", SUB("canceled")));
  const r = await handle(p.corpo, p.assinatura, f.deps);
  assert.deepEqual(r, { status: 200, corpo: { ok: true, resultado: "aplicado" } });
  assert.equal(f.aplicadas.length, 1);
  assert.deepEqual(f.aplicadas[0], {
    evento: "evt_1", tipo: "customer.subscription.updated", userId: USER, cliente: "cus_1", subscricao: "sub_1",
    estado: "ativa", plano: "pro", periodo: "mensal", renovaEm: new Date(1800100000 * 1000).toISOString(),
    cancelarNoFim: false, lidoEm: new Date(AGORA).toISOString(), lugares: null,
  });
});

test("evento repetido: a segunda vez não aplica nada", async () => {
  const f = falso();
  const p = await pedido(EV("customer.subscription.updated", SUB()));
  await handle(p.corpo, p.assinatura, f.deps);
  const r = await handle(p.corpo, p.assinatura, f.deps);
  assert.equal(r.corpo.resultado, "repetido");
  assert.equal(f.aplicadas.length, 1);
});

test("fora de ordem: cada evento aplica o estado atual lido ao Stripe", async () => {
  // O "deleted" chega antes do "updated" antigo; o Stripe diz "canceled" nos dois.
  const f = falso(SUB("canceled"));
  const a = await pedido(EV("customer.subscription.deleted", SUB("canceled"), "evt_2"));
  const b = await pedido(EV("customer.subscription.updated", SUB("active"), "evt_1"));
  await handle(a.corpo, a.assinatura, f.deps);
  await handle(b.corpo, b.assinatura, f.deps);
  assert.deepEqual(f.aplicadas.map((x) => x.estado), ["cancelada", "cancelada"]);
});

test("checkout concluído: país vendável aplica; fora, cancela e regista anomalia", async () => {
  const sessao = (pais: string) => ({ object: "checkout.session", mode: "subscription", subscription: "sub_1", customer_details: { address: { country: pais } } });
  const f = falso();
  const p = await pedido(EV("checkout.session.completed", sessao("PT")));
  assert.equal((await handle(p.corpo, p.assinatura, f.deps)).corpo.resultado, "aplicado");
  assert.ok(!f.chamadas.includes("cancelar sub_1"));
  const g = falso(SUB("canceled"), false);
  const q = await pedido(EV("checkout.session.completed", sessao("US"), "evt_9"));
  await handle(q.corpo, q.assinatura, g.deps);
  // O Stripe já diz "canceled": não se cancela outra vez, mas a anomalia fica.
  assert.ok(!g.chamadas.includes("cancelar sub_1"));
  assert.ok(g.chamadas.includes("anomalia pais_nao_vendavel"));
  const k = falso(SUB("active"), false);
  const qa = await pedido(EV("checkout.session.completed", sessao("US"), "evt_8"));
  await handle(qa.corpo, qa.assinatura, k.deps);
  assert.ok(k.chamadas.includes("cancelar sub_1"));
  assert.equal(k.aplicadas[0].estado, "cancelada");
  assert.equal(g.aplicadas[0].estado, "cancelada");
  // Pagamento único (não subscrição): ignorado.
  const h = falso();
  const r = await pedido(EV("checkout.session.completed", { ...sessao("PT"), mode: "payment" }, "evt_3"));
  assert.equal((await handle(r.corpo, r.assinatura, h.deps)).corpo.resultado, "ignorado");
});

test("fatura: encontra a subscrição pela API nova e pela antiga", async () => {
  const f = falso(SUB("past_due"));
  const nova = await pedido(EV("invoice.payment_failed", { object: "invoice", parent: { subscription_details: { subscription: "sub_1" } } }, "evt_4"));
  assert.equal((await handle(nova.corpo, nova.assinatura, f.deps)).corpo.resultado, "aplicado");
  const antiga = await pedido(EV("invoice.paid", { object: "invoice", subscription: "sub_1" }, "evt_5"));
  assert.equal((await handle(antiga.corpo, antiga.assinatura, f.deps)).corpo.resultado, "aplicado");
  assert.deepEqual(f.aplicadas.map((x) => x.estado), ["pagamento_falhou", "pagamento_falhou"]);
});

test("ignorados: outros tipos, primeiro pagamento por acabar, subscrição que já não existe", async () => {
  const f = falso();
  const p = await pedido(EV("customer.created", { object: "customer", id: "cus_1" }));
  assert.equal((await handle(p.corpo, p.assinatura, f.deps)).corpo.resultado, "ignorado");
  const g = falso(SUB("incomplete"));
  const q = await pedido(EV("customer.subscription.created", SUB("incomplete")));
  assert.equal((await handle(q.corpo, q.assinatura, g.deps)).corpo.resultado, "ignorado");
  const h = falso(null);
  const r = await pedido(EV("customer.subscription.updated", SUB()));
  assert.equal((await handle(r.corpo, r.assinatura, h.deps)).corpo.resultado, "ignorado");
  assert.deepEqual([...f.aplicadas, ...g.aplicadas, ...h.aplicadas], []);
});

test("preço que não é nosso: subir não aplica; descer aplica sempre (mantém o plano)", async () => {
  const f = falso(SUB("active", "price_OUTRO"));
  const p = await pedido(EV("customer.subscription.updated", SUB()));
  assert.equal((await handle(p.corpo, p.assinatura, f.deps)).corpo.resultado, "anomalia");
  assert.ok(f.chamadas.includes("anomalia preco_desconhecido"));
  assert.deepEqual(f.aplicadas, []);
  const g = falso(SUB("canceled", "price_OUTRO"));
  const q = await pedido(EV("customer.subscription.deleted", SUB("canceled"), "evt_7"));
  assert.equal((await handle(q.corpo, q.assinatura, g.deps)).corpo.resultado, "aplicado");
  assert.equal(g.aplicadas[0].estado, "cancelada");
  assert.equal(g.aplicadas[0].plano, null);
  assert.ok(g.chamadas.includes("anomalia preco_desconhecido"));
});

test("evento de outro modo: ignorado, nada lido nem aplicado", async () => {
  const f = falso();
  const p = await pedido({ ...EV("customer.subscription.updated", SUB()), livemode: true });
  assert.equal((await handle(p.corpo, p.assinatura, f.deps)).corpo.resultado, "ignorado");
  assert.deepEqual(f.chamadas, []);
  // Com a chave real, o de teste não vale e o real aplica-se.
  const g = falso();
  g.deps.real = true;
  const t = await pedido(EV("customer.subscription.updated", SUB()));
  assert.equal((await handle(t.corpo, t.assinatura, g.deps)).corpo.resultado, "ignorado");
  assert.deepEqual(g.chamadas, []);
  assert.equal((await handle(p.corpo, p.assinatura, g.deps)).corpo.resultado, "aplicado");
});

test("evento mal formado: 400; falha da base de dados: 500 (o Stripe volta a tentar)", async () => {
  const f = falso();
  const p = await pedido({ id: "nao", type: "x", data: { object: {} } });
  assert.equal((await handle(p.corpo, p.assinatura, f.deps)).status, 400);
  const g = falso();
  g.deps.aplicar = async () => { throw new Error("bd em baixo"); };
  const q = await pedido(EV("customer.subscription.updated", SUB()));
  assert.equal((await handle(q.corpo, q.assinatura, g.deps)).status, 500);
});

test("reembolso e disputa: anomalia, o plano não muda", async () => {
  const f = falso();
  const p = await pedido(EV("charge.refunded", { object: "charge", id: "ch_1", customer: "cus_1", amount_refunded: 500 }));
  assert.equal((await handle(p.corpo, p.assinatura, f.deps)).corpo.resultado, "anomalia");
  const q = await pedido(EV("charge.dispute.created", { object: "dispute", id: "dp_1", charge: "ch_1", amount: 500 }, "evt_2"));
  assert.equal((await handle(q.corpo, q.assinatura, f.deps)).corpo.resultado, "anomalia");
  assert.ok(f.chamadas.includes("anomalia reembolso") && f.chamadas.includes("anomalia disputa"));
  assert.deepEqual(f.aplicadas, []);
});

test("país do cartão de fora: anomalia sem bloquear", async () => {
  const sub = { ...SUB(), default_payment_method: { card: { country: "US" } } };
  const f = falso(sub);
  f.deps.paisVendavel = async (p) => p === "PT";
  const p = await pedido(EV("checkout.session.completed", { object: "checkout.session", mode: "subscription", subscription: "sub_1", customer_details: { address: { country: "PT" } } }));
  assert.equal((await handle(p.corpo, p.assinatura, f.deps)).corpo.resultado, "aplicado");
  assert.ok(f.chamadas.includes("anomalia pais_cartao"));
  assert.ok(!f.chamadas.includes("cancelar sub_1"));
  assert.equal(f.aplicadas[0].estado, "ativa");
});

test("hora de leitura: a de antes de perguntar ao Stripe", async () => {
  let t = 1_800_000_000_000;
  const f = falso();
  f.deps.agora = () => t;
  const original = f.deps.buscarSubscricao;
  f.deps.buscarSubscricao = async (id) => { t += 5000; return original(id); };
  const p = await pedido(EV("customer.subscription.updated", SUB()), 1_800_000_000);
  await handle(p.corpo, p.assinatura, f.deps);
  assert.equal(f.aplicadas[0].lidoEm, new Date(1_800_000_000_000).toISOString());
});

test("Equipa com lugares extra (4.4): aplica os lugares lidos ao Stripe; item estranho fica anomalia", async () => {
  const precos = { equipa_mensal: "price_EM", lugar_mensal: "price_LM", lugar_anual: "price_LA" };
  const comItens = (status: string, itens: unknown[]) => ({ ...SUB(status), items: { data: itens } });
  const plano = { id: "si_1", price: { id: "price_EM" }, quantity: 1, current_period_end: 1800100000 };
  const extra = (q: number, preco = "price_LM") => ({ id: "si_2", price: { id: preco }, quantity: q, current_period_end: 1800100000 });

  const f = falso(comItens("active", [plano, extra(2)]));
  f.deps.precos = precos;
  let p = await pedido(EV("customer.subscription.updated", SUB()));
  assert.equal((await handle(p.corpo, p.assinatura, f.deps)).corpo.resultado, "aplicado");
  assert.equal(f.aplicadas[0].plano, "equipa");
  assert.equal(f.aplicadas[0].lugares, 5);

  // Só o plano: 3 lugares.
  const g = falso(comItens("active", [plano]));
  g.deps.precos = precos;
  p = await pedido(EV("customer.subscription.updated", SUB()));
  await handle(p.corpo, p.assinatura, g.deps);
  assert.equal(g.aplicadas[0].lugares, 3);

  // Lugar de outro período, ou acima do máximo: não sobe, regista a anomalia.
  for (const e of [extra(2, "price_LA"), extra(18)]) {
    const h = falso(comItens("active", [plano, e]));
    h.deps.precos = precos;
    p = await pedido(EV("customer.subscription.updated", SUB()));
    assert.equal((await handle(p.corpo, p.assinatura, h.deps)).corpo.resultado, "anomalia");
    assert.ok(h.chamadas.includes("anomalia preco_desconhecido"));
    assert.equal(h.aplicadas.length, 0);
  }

  // A descer com itens estranhos: aplica sem plano nem lugares (ficam os que estavam).
  const k = falso(comItens("canceled", [plano, extra(18)]));
  k.deps.precos = precos;
  p = await pedido(EV("customer.subscription.deleted", SUB()));
  await handle(p.corpo, p.assinatura, k.deps);
  assert.equal(k.aplicadas[0].estado, "cancelada");
  assert.equal(k.aplicadas[0].plano, null);
  assert.equal(k.aplicadas[0].lugares, null);
});

test("preço antigo do Super Admin: quem ainda o paga continua com o plano; sem base de dados, o Stripe volta a tentar", async () => {
  const f = falso(SUB("active", "price_VELHO"));
  f.deps.lerPrecos = async () => ({ precos: { pro_mensal: "price_NOVO" }, antigos: { price_VELHO: "pro_mensal" } });
  const p = await pedido(EV("customer.subscription.updated", SUB("active", "price_VELHO")));
  const r = await handle(p.corpo, p.assinatura, f.deps);
  assert.equal(r.status, 200);
  assert.equal(f.aplicadas[0]?.plano, "pro");
  assert.equal(f.aplicadas[0]?.periodo, "mensal");

  const g = falso(SUB("active"));
  g.deps.lerPrecos = async () => { throw new Error("bd"); };
  const q = await pedido(EV("customer.subscription.updated", SUB("active"), "evt_2"));
  assert.equal((await handle(q.corpo, q.assinatura, g.deps)).status, 500);
  assert.deepEqual(g.aplicadas, []);
});
