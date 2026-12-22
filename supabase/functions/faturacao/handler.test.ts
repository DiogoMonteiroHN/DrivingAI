import assert from "node:assert/strict";
import { test } from "node:test";
import { clienteDaCompra, formularioAninhado, lerFaturaStripe, moloni, motivoErro, type Pedido, type PrecoNosso, type Resposta, vendus } from "../_shared/faturacao.ts";
import { type CompraRef, type Config, type Deps, handle } from "./handler.ts";

const U = { id: "00000000-0000-0000-0000-0000000000a1" };
const ID = "LM0123456789AB";
const AGORA = Date.parse("2026-12-22T23:30:00Z");
const NIF = "123456789";
const PAG = { pag_multibanco: "1", pag_mbway: "2", pag_cartao: "3" };
const VENDUS: Config = { programa: "vendus", ligado: true, iva: "normal", verificado: true, nif: "232407690", opcoes: { caixa: "9", ...PAG }, credenciais: { api: "chave" } };
const MOLONI: Config = {
  programa: "moloni", ligado: true, iva: "normal", verificado: true, nif: "232407690", opcoes: { empresa: "5", serie: "6", imposto: "7", unidade: "8", prazo: "4", ...PAG },
  credenciais: { id: "app", segredo: "seg", tokens: JSON.stringify({ access: "token-velho-1", refresh: "refresca-1", ate: AGORA + 3_000_000, renovar_ate: AGORA + 9e8 }) },
};
const COMPRA: CompraRef = {
  id: ID, valor_cents: 1490, plano: "pro", periodo: "mensal", metodo: "mbway", pago_em: "2026-12-22T10:00:00Z", conta: true,
  pais: "PT", codigo_postal: "1000-001", localidade: "Lisboa", rua: "Rua A 1", nif: NIF, nome: "Ana A",
};
const ok = (json: unknown, status = 200): Resposta => ({ status, json });

const preco = (p: unknown): PrecoNosso | null => (p === "price_pro" ? { tipo: "plano", plano: "pro", periodo: "mensal" } : p === "price_lugar" ? { tipo: "lugar", plano: "equipa", periodo: "mensal" } : null);
const PROCURAR = async () => ({ resultado: "procurar", tentativa: "t2" });

function falso(c: Config | null, pedir: (p: Pedido) => Resposta | Error, x: Partial<Deps> = {}) {
  const log: string[] = [];
  const pedidos: Pedido[] = [];
  const deps: Deps = {
    agora: () => AGORA, eSuperAdmin: async () => true, volta: "https://site.pt/pt/admin/pagamentos/moloni", config: async () => c,
    guardarTokens: async (t) => { log.push(`tokens ${t.access}`); }, marcar: async (p, n) => { log.push(`${p} ${n}`); },
    compra: async (id) => (id === ID ? COMPRA : null), reservar: async (_i, p, v) => { log.push(`reservar ${p} ${v}`); return { resultado: "ok", tentativa: "t1" }; }, confirmar: async () => true,
    fechar: async (_i, _t, _a, e) => { log.push(`fechar ${e.estado} ${e.numero ?? ""}`.trim()); return true; },
    estados: async () => ({}), stripe: null, precoDe: async () => preco,
    pedir: async (p) => { pedidos.push(p); const res = pedir(p); if (res instanceof Error) throw res; return res; },
    ...x,
  };
  return { deps, log, pedidos };
}
const emitir = (d: Deps, id = ID) => handle(U, { acao: "emitir", id }, d);
const criou = (p: Pedido) => p.metodo === "POST" && p.url.endsWith("/documents/");

test("só com sessão e Super Admin; pedidos estranhos recusados", async () => {
  const f = falso(VENDUS, () => ok({}));
  assert.equal((await handle(null, { acao: "emitir", id: ID }, f.deps)).status, 401);
  assert.equal((await handle(U, { acao: "emitir", id: ID }, { ...f.deps, eSuperAdmin: async () => false })).status, 403);
  for (const b of [null, {}, { acao: "emitir" }, { acao: "emitir", id: "LM1" }, { acao: "emitir", id: "in_../x" }, { acao: "verificar", programa: "x" }]) assert.equal((await handle(U, b, f.deps)).status, 400);
  assert.equal(f.pedidos.length, 0);
});

test("Vendus: emite com o valor pago, o IVA e o cliente certos, e guarda o número", async () => {
  const f = falso(VENDUS, (p) => (criou(p) ? ok({ id: 77, number: "FR 01P2026/1", amount_gross: "14.90" }, 201) : ok({ errors: [] }, 404)));
  const s = await emitir(f.deps);
  assert.deepEqual(s.corpo, { ok: true, numero: "FR 01P2026/1" });
  assert.deepEqual(f.log, ["reservar vendus 1490", "fechar emitida FR 01P2026/1"]);
  const c = JSON.parse(f.pedidos.find(criou)!.corpo!);
  assert.equal(c.type, "FR"); assert.equal(c.mode, "normal"); assert.equal(c.external_reference, ID);
  assert.deepEqual(c.payments, [{ id: 2, amount: "14.90" }]);
  assert.equal(c.items[0].gross_price, "14.90"); assert.equal(c.items[0].tax_id, "NOR");
  assert.equal(c.client.fiscal_id, NIF); assert.equal(c.client.send_email, "no");
});

test("Vendus: consumidor final não leva cliente; isento leva o motivo M10", async () => {
  const f = falso({ ...VENDUS, iva: "isento" }, (p) => (criou(p) ? ok({ id: 77, number: "FR A/1", amount_gross: 14.9 }) : ok([], 200)), { compra: async () => ({ ...COMPRA, nif: null }) });
  assert.equal((await emitir(f.deps)).status, 200);
  const c = JSON.parse(f.pedidos.find(criou)!.corpo!);
  assert.equal("client" in c, false);
  assert.equal(c.items[0].tax_id, "ISE"); assert.equal(c.items[0].tax_exemption, "M10");
});

test("Vendus: sem resposta fica incerta; recusada fica erro; nunca se dá por emitida", async () => {
  const casos: [Resposta | Error, string, string][] = [
    [new Error("tempo"), "incerta", "incerta"], [ok("<html>", 502), "incerta", "incerta"], [ok({ ok: 1 }, 201), "incerta", "incerta"], [ok({}, 409), "incerta", "incerta"],
    [ok({ errors: [{ code: "A001", message: "Caixa fechada" }] }, 403), "erro", "recusada"],
  ];
  for (const [res, estado, erro] of casos) {
    const f = falso(VENDUS, (p) => (criou(p) ? res : ok({}, 404)));
    const s = await emitir(f.deps);
    assert.equal(s.corpo.erro, erro);
    assert.equal(f.log.at(-1), `fechar ${estado}`);
  }
});

test("Vendus: se já lá está, fica com essa e não cria outra; na dúvida não cria", async () => {
  const doc = { id: 77, number: "FR A/1", amount_gross: "14.90", external_reference: ID, status: "N" };
  const achou = falso(VENDUS, () => ok([doc]), { reservar: PROCURAR });
  assert.equal((await emitir(achou.deps)).corpo.numero, "FR A/1");
  assert.equal(achou.pedidos.some(criou), false);
  // Anulada, repetida, filtro ignorado (vem de outra compra), procura em baixo.
  for (const res of [ok([{ ...doc, status: "A" }]), ok([doc, { ...doc, id: 78 }]), ok([{ ...doc, external_reference: "outra" }]), ok([{ ...doc, external_reference: undefined }]), ok("x", 500)]) {
    const f = falso(VENDUS, () => res, { reservar: PROCURAR });
    assert.equal((await emitir(f.deps)).corpo.erro, "incerta");
    assert.equal(f.pedidos.some(criou), false);
  }
});

test("a reserva manda: já emitida, à espera ou tentada no outro programa não chega ao programa", async () => {
  for (const [res, erro] of [["emitida", "ja_emitida"], ["espera", "espera"], ["outro_programa", "outro_programa"]]) {
    const f = falso(VENDUS, () => ok({}), { reservar: async () => ({ resultado: res }) });
    assert.equal((await emitir(f.deps)).corpo.erro, erro);
    assert.equal(f.pedidos.length, 0);
  }
});

test("fica para fazer à mão: fora de Portugal, ilhas, NIF estrangeiro, conta apagada", async () => {
  for (const [x, motivo] of [[{ pais: "ES" }, "pais"], [{ codigo_postal: "9000-001" }, "ilhas"], [{ nif: "111111111" }, "nif"], [{ conta: false }, "conta"], [{ codigo_postal: "" }, "dados"]] as const) {
    const f = falso(VENDUS, () => ok({}), { compra: async () => ({ ...COMPRA, ...x }) });
    assert.deepEqual((await emitir(f.deps)).corpo, { ok: false, erro: "a_mao", motivo });
    assert.deepEqual(f.log, []);
  }
  assert.equal(clienteDaCompra({ ...COMPRA, codigo_postal: "9000-001" }, "isento").ok, true);
});

test("emitida mas por gravar: diz o número e avisa", async () => {
  const f = falso(VENDUS, (p) => (criou(p) ? ok({ id: 77, number: "FR A/1", amount_gross: "15.00" }) : ok({}, 404)), { fechar: async () => { throw new Error("23505"); } });
  const s = await emitir(f.deps);
  assert.equal(s.corpo.numero, "FR A/1");
  assert.equal(s.corpo.aviso, "por_gravar");
});

/** Moloni a fingir, com um documento em memória. */
function moloniFalso(x: { total?: number; falhaFecho?: boolean; existentes?: Record<string, unknown>[]; clientes?: Record<string, unknown>[]; nome?: string; naoFecha?: boolean } = {}) {
  let status = 0;
  let vat = "";
  let nome = x.nome ?? "Ana A";
  let apagados = 0;
  const caminhos: string[] = [];
  const pedir = (p: Pedido): Resposta | Error => {
    const caminho = new URL(p.url).pathname.replace(/^\/v1\/|\/$/g, "");
    caminhos.push(caminho);
    const c = new URLSearchParams(p.corpo);
    switch (caminho) {
      case "invoiceReceipts/getAll": return ok(x.existentes ?? []);
      case "customers/getByVat": vat = c.get("vat")!; return ok(x.clientes ?? []);
      case "customers/getByNumber": vat = "999999990"; return ok((x.clientes ?? []).filter((f) => f.number === c.get("number")));
      case "customers/getNextNumber": return ok({ number: "12" });
      case "customers/insert": nome = c.get("name")!; return ok({ valid: 1, customer_id: 31 });
      case "products/getByReference": case "productCategories/getAll": return ok([]);
      case "productCategories/insert": return ok({ valid: 1, category_id: 40 });
      case "products/insert": return ok({ valid: 1, product_id: 41 });
      case "invoiceReceipts/insert": assert.equal(c.get("status"), "0"); return ok({ valid: 1, document_id: 50 });
      case "invoiceReceipts/update": if (x.falhaFecho) { status = 1; return new Error("tempo"); } if (!x.naoFecha) status = 1; return ok(x.naoFecha ? ["1 date"] : { valid: 1, document_id: 50 });
      case "invoiceReceipts/delete": apagados++; return ok({ valid: 1 });
      case "invoiceReceipts/getOne": return ok({ document_id: Number(c.get("document_id")), status: c.get("document_id") === "50" ? status : 1, number: 3, net_value: x.total ?? 14.9, document_set: { name: "2026" }, our_reference: ID, entity_vat: vat || NIF, entity_name: nome });
      default: throw new Error(caminho);
    }
  };
  return { pedir, caminhos, apagados: () => apagados };
}

test("Moloni: rascunho, confere o total e só depois fecha", async () => {
  const m = moloniFalso();
  const f = falso(MOLONI, m.pedir);
  const s = await emitir(f.deps);
  assert.deepEqual(s.corpo, { ok: true, numero: "FR 2026/3" });
  assert.deepEqual(m.caminhos.slice(-4), ["invoiceReceipts/insert", "invoiceReceipts/getOne", "invoiceReceipts/update", "invoiceReceipts/getOne"]);
  const c = new URLSearchParams(f.pedidos.find((p) => p.url.includes("Receipts/insert"))!.corpo);
  assert.equal(c.get("date"), "2026-12-22"); assert.equal(c.get("our_reference"), ID); assert.equal(c.get("products[0][price]"), "12.113821");
  assert.equal(c.get("payments[0][payment_method_id]"), "2"); assert.equal(c.get("products[0][taxes][0][tax_id]"), "7");
});

test("Moloni: total errado apaga o rascunho; não fecha é erro; sem resposta ao fechar é incerta", async () => {
  const mau = moloniFalso({ total: 14.91 });
  const a = falso(MOLONI, mau.pedir);
  assert.equal((await emitir(a.deps)).corpo.erro, "recusada");
  assert.equal(mau.apagados(), 1); assert.equal(mau.caminhos.includes("invoiceReceipts/update"), false);
  assert.equal((await emitir(falso(MOLONI, moloniFalso({ naoFecha: true }).pedir).deps)).corpo.erro, "recusada");
  assert.equal((await emitir(falso(MOLONI, moloniFalso({ falhaFecho: true }).pedir).deps)).corpo.erro, "incerta");
});

test("Moloni: se já está fechada fica com essa; a ficha do cliente tem de ser a certa", async () => {
  const ha = moloniFalso({ existentes: [{ document_id: 60, our_reference: ID }] });
  assert.equal((await emitir(falso(MOLONI, ha.pedir, { reservar: PROCURAR }).deps)).corpo.numero, "FR 2026/3");
  assert.equal(ha.caminhos.includes("invoiceReceipts/insert"), false);
  // Só serve uma ficha com o NIF e os mesmos dados; tudo o resto pára antes de criar.
  const boa = { customer_id: 30, vat: NIF, number: "7", name: "ANA  Á", address: "Rua A, 1", zip_code: "1000-001", city: "lisboa" };
  const f = falso(MOLONI, moloniFalso({ clientes: [boa] }).pedir);
  assert.equal((await emitir(f.deps)).status, 200);
  assert.equal(new URLSearchParams(f.pedidos.find((p) => p.url.includes("Receipts/insert"))!.corpo).get("customer_id"), "30");
  for (const clientes of [[boa, { ...boa, customer_id: 31 }], [{ ...boa, name: "Rui B" }], [{ ...boa, address: "Rua Antiga 9" }]]) {
    const m = moloniFalso({ clientes });
    const s = await emitir(falso(MOLONI, m.pedir).deps);
    assert.equal(s.corpo.erro, "recusada"); assert.equal(String(s.corpo.motivo).includes(NIF), false, "o NIF não vai no motivo");
    assert.equal(m.caminhos.includes("invoiceReceipts/insert"), false);
  }
});

test("Moloni: consumidor final só na nossa ficha, nunca na de uma pessoa com o 999999990", async () => {
  const sem = { compra: async () => ({ ...COMPRA, nif: null }) };
  const joao = { customer_id: 30, vat: "999999990", number: "5", name: "João Silva" };
  const m = moloniFalso({ clientes: [joao, { ...joao, customer_id: 32, number: "6" }] });
  const f = falso(MOLONI, m.pedir, sem);
  assert.equal((await emitir(f.deps)).status, 200);
  const novo = new URLSearchParams(f.pedidos.find((p) => p.url.includes("customers/insert"))!.corpo);
  assert.equal(novo.get("number"), "LAPSMATE-CF"); assert.equal(novo.get("name"), "Consumidor final");
  const nossa = moloniFalso({ clientes: [joao, { ...joao, customer_id: 33, number: "LAPSMATE-CF", name: "Consumidor final" }], nome: "Consumidor final" });
  assert.equal((await emitir(falso(MOLONI, nossa.pedir, sem).deps)).status, 200);
  assert.equal(nossa.caminhos.includes("customers/insert"), false);
  assert.equal((await emitir(falso(MOLONI, moloniFalso({ clientes: [{ ...joao, number: "LAPSMATE-CF" }] }).pedir, sem).deps)).corpo.erro, "recusada");
});

test("uma tentativa que ficou para trás não pede o documento nem fecha o rascunho", async () => {
  const v = falso(VENDUS, () => ok({}, 404), { confirmar: async () => false });
  assert.equal((await emitir(v.deps)).corpo.erro, "espera");
  assert.equal(v.pedidos.some(criou), false);
  const m = moloniFalso();
  assert.equal((await emitir(falso(MOLONI, m.pedir, { confirmar: async () => false }).deps)).corpo.erro, "espera");
  assert.equal(m.caminhos.includes("invoiceReceipts/insert"), true); assert.equal(m.caminhos.includes("invoiceReceipts/update"), false);
  assert.equal(m.apagados(), 1, "não deixa o rascunho para trás");
});

test("base de dados em baixo: antes de reservar nada se pede; depois de pedir nunca se diz que não saiu", async () => {
  const a = falso(VENDUS, () => ok({}), { reservar: async () => { throw new Error("rede"); } });
  assert.equal((await emitir(a.deps)).corpo.erro, "reserva"); assert.equal(a.pedidos.length, 0);
  const b = falso(VENDUS, (p) => (criou(p) ? new Error("tempo") : ok({}, 404)), { fechar: async () => { throw new Error("rede"); } });
  assert.equal((await emitir(b.deps)).corpo.erro, "incerta");
});

test("Vendus: ficha do cliente com outros dados pára antes de emitir; NIF da empresa mudado também", async () => {
  const ficha = { id: 1, fiscal_id: NIF, name: "Ana A", address: "Rua A 1", postalcode: "1000-001", city: "Lisboa" };
  const com = (x: unknown[]) => falso(VENDUS, (p) => (criou(p) ? ok({ id: 77, number: "FR A/1", amount_gross: "14.90" }) : p.url.includes("/clients/") ? ok(x) : ok({}, 404)));
  assert.equal((await emitir(com([ficha]).deps)).status, 200);
  for (const x of [[{ ...ficha, name: "Rui B" }], [ficha, { ...ficha, id: 2 }], [{ ...ficha, fiscal_id: "500000000" }]]) {
    const f = com(x);
    assert.equal((await emitir(f.deps)).corpo.erro, "recusada"); assert.equal(f.pedidos.some(criou), false);
  }
  assert.equal((await emitir(falso({ ...VENDUS, verificado: false }, () => ok({})).deps)).corpo.erro, "por_verificar");
  assert.equal(motivoErro(ok({ message: "NIF 123 456 789 de a@x.pt inválido" }, 400)), "400: NIF … de … inválido");
  assert.deepEqual(moloni.listas({ series: ok([{ document_set_id: 1, name: "2026" }, { document_set_id: 2, name: "Série A" }]), impostos: ok([]), unidades: ok([]), prazos: ok([]), pagamentos: ok([]) }).serie, [{ id: "1", nome: "2026" }]);
});

test("Moloni: sessão renova-se quando passa a hora; expirada pede para ligar outra vez", async () => {
  const velha = (t: object) => ({ ...MOLONI, credenciais: { ...MOLONI.credenciais, tokens: JSON.stringify({ access: "token-velho-1", refresh: "refresca-1", ate: AGORA - 1, renovar_ate: AGORA + 1e6, ...t }) } });
  const m = moloniFalso();
  const f = falso(velha({}), (p) => (p.url.includes("/grant/") ? ok({ access_token: "token-novo-22", refresh_token: "refresca-22", expires_in: 3600 }) : m.pedir(p)));
  assert.equal((await emitir(f.deps)).status, 200);
  assert.ok(f.log.includes("tokens token-novo-22")); assert.ok(f.pedidos[1].url.includes("token-novo-22"));
  const g = falso(velha({ renovar_ate: AGORA - 1 }), () => ok({}));
  assert.deepEqual((await handle(U, { acao: "verificar", programa: "moloni" }, g.deps)).corpo, { ok: false, erro: "ligar_moloni" });
});

test("ligar ao Moloni: endereço certo e código trocado pela sessão", async () => {
  const f = falso(MOLONI, () => ok({ access_token: "token-novo-22", refresh_token: "refresca-22", expires_in: 3600 }));
  const u = new URL(String((await handle(U, { acao: "moloni_ligar" }, f.deps)).corpo.url));
  assert.equal(u.hostname, "www.moloni.pt"); assert.equal(u.searchParams.get("redirect_uri"), "https://site.pt/pt/admin/pagamentos/moloni");
  assert.equal((await handle(U, { acao: "moloni_codigo", codigo: "abc&x=1" }, f.deps)).status, 400);
  assert.equal((await handle(U, { acao: "moloni_codigo", codigo: "codigo123" }, f.deps)).status, 200);
  assert.deepEqual(f.log, ["tokens token-novo-22"]);
});

test("verificar: só aceita a conta com o NIF da empresa", async () => {
  const conta = (nif: string) => falso(VENDUS, (p) => (p.url.endsWith("/account/") ? ok({ fiscal_id: nif }) : p.url.includes("registers") ? ok([{ id: 9, title: "Loja" }]) : ok([{ id: 1, title: "MB" }])));
  const certa = conta("PT232407690");
  assert.deepEqual(((await handle(U, { acao: "verificar", programa: "vendus" }, certa.deps)).corpo.listas as Record<string, unknown>).caixa, [{ id: "9", nome: "Loja" }]);
  assert.deepEqual(certa.log, ["vendus true"]);
  const outra = conta("500000000");
  assert.equal((await handle(U, { acao: "verificar", programa: "vendus" }, outra.deps)).corpo.erro, "outro_nif");
  assert.deepEqual(outra.log, ["vendus false"]);
});

test("ensaio: Vendus em modo de testes; Moloni apaga o rascunho e não fecha", async () => {
  const v = falso(VENDUS, () => ok({ id: 1, number: "FR T/1", amount_gross: "14.90" }));
  assert.equal((await handle(U, { acao: "ensaiar", programa: "vendus" }, v.deps)).status, 200);
  assert.equal(JSON.parse(v.pedidos[0].corpo!).mode, "tests");
  const m = moloniFalso();
  assert.equal((await handle(U, { acao: "ensaiar", programa: "moloni" }, falso(MOLONI, m.pedir).deps)).status, 200);
  assert.equal(m.apagados(), 1); assert.equal(m.caminhos.includes("invoiceReceipts/update"), false);
});

const IN = {
  id: "in_1", customer: "cus_1", status: "paid", amount_paid: 1490, total: 1490, currency: "eur", created: 1_798_000_000, number: "A-1", customer_name: "Ana", customer_email: "a@x.pt",
  customer_address: { country: "PT", postal_code: "1000-001", city: "Lisboa", line1: "Rua A 1", line2: null }, customer_tax_ids: [{ type: "eu_vat", value: `PT${NIF}` }],
  total_taxes: [{ amount: 279 }], lines: { data: [{ pricing: { price_details: { price: "price_pro" } } }] },
};
test("cartão: lê as faturas do Stripe dos nossos planos e emite pelo que foi pago", async () => {
  const plano = preco;
  const linha = IN.lines.data[0];
  for (const data of [[{ price: { id: "price_lugar" } }], [linha, { price: { id: "price_lugar" } }], [{ ...linha, proration: true }], [linha, { price: { id: "price_x" } }], [{ ...linha, quantity: 2 }]]) {
    assert.equal(lerFaturaStripe({ ...IN, lines: { data } }, plano)!.motivo, "misto");
  }
  assert.equal(lerFaturaStripe({ ...IN, lines: { data: [{ price: { id: "price_x" } }] } }, plano), null, "outra coisa vendida na mesma conta");
  assert.equal(lerFaturaStripe({ ...IN, amount_paid: 0 }, plano), null);
  assert.equal(lerFaturaStripe({ ...IN, currency: "usd" }, plano)!.motivo, "moeda");
  assert.equal(lerFaturaStripe({ ...IN, amount_paid: 1000 }, plano)!.motivo, "valor");
  assert.equal(lerFaturaStripe({ ...IN, customer_tax_ids: [{ type: "eu_vat", value: "ESB12345678" }] }, plano)!.motivo, "nif");
  let cobranca: Record<string, unknown> = { amount: 1490, paid: true, created: 1_798_000_010, amount_refunded: 0, refunded: false, disputed: false };
  let fatura: Record<string, unknown> = IN;
  const f = falso(VENDUS, (p) => (criou(p) ? ok({ id: 77, number: "FR A/2", amount_gross: "14.90" }) : ok({}, 404)), {
    stripe: async (c) => (c.startsWith("/v1/charges") ? ok({ data: [cobranca] }) : c.includes("?") ? ok({ data: [IN, { ...IN, id: "in_2", status: "open" }, { ...IN, id: "in_3", lines: { data: [] } }], has_more: false }) : ok(fatura)),
    estados: async () => ({ in_1: { estado: "emitida", numero: "FR A/2", erro: null, programa: "vendus" } }),
  });
  const l = (await handle(U, { acao: "cartao" }, f.deps)).corpo.lista as Record<string, unknown>[];
  assert.equal((await handle(U, { acao: "cartao" }, f.deps)).corpo.outras, 1, "paga com um preço que não é nosso");
  assert.equal(l.length, 1); assert.equal(l[0].iva_cents, 279);
  assert.equal((await emitir(f.deps, "in_1")).corpo.numero, "FR A/2");
  assert.deepEqual(JSON.parse(f.pedidos.at(-1)!.corpo!).payments, [{ id: 3, amount: "14.90" }]);
  const boa = cobranca;
  for (const x of [{ amount_refunded: 500 }, { disputed: true }, { amount: 100 }, { created: 1_700_000_000 }]) {
    cobranca = { ...boa, ...x };
    assert.deepEqual((await emitir(f.deps, "in_1")).corpo, { ok: false, erro: "a_mao", motivo: "valor" });
  }
  cobranca = boa;
  assert.equal((await emitir({ ...f.deps, config: async () => ({ ...VENDUS, iva: "isento" }) }, "in_1")).corpo.motivo, "iva");
  fatura = { ...IN, total_taxes: [{ amount: 81 }] };
  assert.equal((await emitir(f.deps, "in_1")).corpo.motivo, "iva");
  assert.equal((await emitir({ ...f.deps, stripe: null }, "in_1")).corpo.erro, "stripe");
});

test("sem programa ligado ou com escolhas em falta não se emite", async () => {
  assert.equal((await emitir(falso(null, () => ok({})).deps)).corpo.erro, "desligado");
  assert.equal((await emitir(falso({ ...VENDUS, opcoes: { caixa: "9" } }, () => ok({})).deps)).corpo.erro, "escolhas");
  assert.equal((await emitir(falso({ ...VENDUS, iva: null }, () => ok({})).deps)).corpo.erro, "escolhas");
});

test("formulário aninhado e procura do Vendus por referência exata", () => {
  assert.equal(decodeURIComponent(formularioAninhado({ a: 1, b: [{ c: "x" }], d: null })), "a=1&b[0][c]=x");
  assert.equal(vendus.lerProcura(ok({}, 404), ID)!.length, 0);
});
