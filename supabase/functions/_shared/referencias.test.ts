// Pedidos e respostas do ifthenpay e do Eupago, com os exemplos das documentações deles.
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  cents, diaLisboa, estadoDaConsulta, estadoDosPagamentos, euros, fimDoDiaLisboa, lerCriado, type Ordem, avisoEupago, avisoIfthenpay, pedidoConsulta, pedidoCriar, pedidoPagamentos,
  pedidosAtivarAviso, telemovel,
} from "./referencias.ts";

const AGORA = Date.parse("2026-12-22T12:00:00Z");
const ID = "LM0123456789AB";
const o = (x: Partial<Ordem>): Ordem => ({ id: ID, fornecedor: "ifthenpay", metodo: "multibanco", modo: "real", valor_cents: 1499, criado_em: "2026-12-22T12:00:00Z", ...x });

test("valores: cêntimos certos, sem contas em vírgula flutuante", () => {
  assert.equal(euros(1499), "14.99");
  assert.equal(euros(37900), "379.00");
  assert.equal(euros(105), "1.05");
  for (const [v, c] of [["14.99", 1499], ["14.99000", 1499], [14.99, 1499], ["379", 37900], ["10.5", 1050], [4.35, 435]] as const) assert.equal(cents(v), c);
  for (const v of ["14,99", "", null, "-1", "14.991", {}, Number.NaN]) assert.equal(cents(v), null);
});

test("telemóvel: só portugueses", () => {
  for (const v of ["912345678", "+351 912 345 678", "00351912345678", "351912345678"]) assert.equal(telemovel(v), "912345678");
  for (const v of ["212345678", "91234567", "+34612345678", "9123456789", "", null, 912345678]) assert.equal(telemovel(v), null);
});

test("prazo: 23:59:59 de Lisboa, no inverno e no verão", () => {
  assert.equal(diaLisboa(AGORA, 3), "2026-12-25");
  assert.equal(diaLisboa(Date.parse("2026-07-01T23:30:00Z"), 0), "2026-07-02");
  assert.equal(fimDoDiaLisboa("2026-12-25"), "2026-12-25T23:59:59.000Z");
  assert.equal(fimDoDiaLisboa("2026-07-02"), "2026-07-02T22:59:59.000Z");
});

test("ifthenpay Multibanco: pedido, resposta e lista de pagos", () => {
  const p = pedidoCriar(o({}), { multibanco: "AAA-000001" }, null, AGORA)!;
  assert.equal(p.url, "https://api.ifthenpay.com/multibanco/reference/init");
  assert.deepEqual(p.corpo, { mbKey: "AAA-000001", orderId: ID, amount: "14.99", description: `LapsMate ${ID}`, expiryDays: 3 });
  assert.equal(pedidoCriar(o({ modo: "teste" }), { multibanco: "AAA-000001" }, null, AGORA)!.url, "https://api.ifthenpay.com/multibanco/reference/sandbox");
  assert.equal(pedidoCriar(o({}), {}, null, AGORA), null);
  const res = { Amount: "14.99", Entity: "11990", ExpiryDate: "25-12-2026", Message: "Success", OrderId: ID, Reference: "000000291", RequestId: "5Qd8gtWLAEUJ6n0lkS5g", Status: "0" };
  const lido = lerCriado(o({}), { status: 200, json: res }, AGORA);
  assert.deepEqual(lido, { ok: true, emitida: { entidade: "11990", referencia: "000000291", pedido_id: "5Qd8gtWLAEUJ6n0lkS5g", expira_em: "2026-12-25T23:59:59.000Z" } });
  for (const mau of [{ Status: "-1", Message: "chave" }, { Amount: "1.00" }, { OrderId: "LM000000000000" }, { Reference: "" }]) {
    assert.equal(lerCriado(o({}), { status: 200, json: { ...res, ...mau } }, AGORA).ok, false, JSON.stringify(mau));
  }
  const emitida = o({ referencia: "000000291", entidade: "11990", pedido_id: "5Qd8gtWLAEUJ6n0lkS5g" });
  assert.deepEqual(pedidoConsulta(emitida, { multibanco: "AAA-000001" })!.corpo,
    { mbKey: "AAA-000001", fromDate: "2026-12-21", toDate: "2026-12-23", orderId: ID });
  const linha = { requestId: "5Qd8gtWLAEUJ6n0lkS5g", orderId: ID, reference: "000000291", amount: "14.99", status: "PAID" };
  const est = (json: unknown, status = 200) => estadoDaConsulta(emitida, { status, json });
  assert.equal(est([linha]), "pago");
  assert.equal(est([{ ...linha, status: "NOT_PAID" }]), "pendente");
  assert.equal(est([{ ...linha, amount: "0.01" }]), "erro");
  assert.equal(est([{ ...linha, requestId: "outro" }]), "erro");
  assert.equal(est([]), "erro", "a nossa referência tem de estar na lista");
  assert.equal(est({ Message: "An error" }), "erro");
  assert.equal(est([linha], 500), "erro");
  assert.equal(pedidoConsulta({ ...emitida, modo: "teste" }, { multibanco: "AAA-000001" }), null);
});

test("ifthenpay MB WAY: nunca em teste; estados documentados", () => {
  const m = o({ metodo: "mbway" });
  assert.deepEqual(pedidoCriar(m, { mbway: "BBB-000001" }, "912345678", AGORA)!.corpo,
    { mbWayKey: "BBB-000001", orderId: ID, amount: "14.99", mobileNumber: "351#912345678", description: `LapsMate ${ID}` });
  assert.equal(pedidoCriar({ ...m, modo: "teste" }, { mbway: "BBB-000001" }, "912345678", AGORA), null);
  assert.equal(pedidoCriar(m, { mbway: "BBB-000001" }, null, AGORA), null);
  const lido = lerCriado(m, { status: 200, json: { Amount: 14.99, Message: "Pending", OrderId: ID, RequestId: "i2szvoUfPYBMWdSxqO3n", Status: "000" } }, AGORA);
  assert.ok(lido.ok && lido.emitida.pedido_id === "i2szvoUfPYBMWdSxqO3n" && lido.emitida.expira_em === "2026-12-22T12:04:00.000Z");
  assert.equal(lerCriado(m, { status: 200, json: { RequestId: "x", Status: "122" } }, AGORA).ok, false);
  const e = { ...m, pedido_id: "i2szvoUfPYBMWdSxqO3n" };
  assert.equal(pedidoConsulta(e, { mbway: "BBB-000001" })!.url,
    "https://api.ifthenpay.com/spg/payment/mbway/status?mbWayKey=BBB-000001&requestId=i2szvoUfPYBMWdSxqO3n");
  for (const [Status, esperado] of [["000", "pago"], ["020", "recusado"], ["122", "recusado"], ["101", "expirado"], ["123", "pendente"]]) {
    assert.equal(estadoDaConsulta(e, { status: 200, json: { RequestId: e.pedido_id, Status } }), esperado);
  }
  assert.equal(estadoDaConsulta(e, { status: 200, json: { RequestId: e.pedido_id, Status: "000", Message: "Success" } }), "pago");
  // "000" também quer dizer "pedido criado, à espera": com essa mensagem nunca conta como pago.
  assert.equal(estadoDaConsulta(e, { status: 200, json: { RequestId: e.pedido_id, Status: "000", Message: "Pending" } }), "pendente");
  assert.equal(estadoDaConsulta(e, { status: 200, json: { RequestId: "outro", Status: "000" } }), "erro");
});

test("Eupago: Multibanco e MB WAY na sandbox e em produção", () => {
  const e = o({ fornecedor: "eupago", modo: "teste" });
  const p = pedidoCriar(e, { api: "demo-1" }, null, AGORA)!;
  assert.equal(p.url, "https://sandbox.eupago.pt/clientes/rest_api/multibanco/create");
  assert.deepEqual(p.corpo, { chave: "demo-1", valor: 14.99, id: ID, data_fim: "2026-12-25", per_dup: 0 });
  assert.equal(pedidoCriar({ ...e, modo: "real" }, { api: "r" }, null, AGORA)!.url, "https://clientes.eupago.pt/clientes/rest_api/multibanco/create");
  const lido = lerCriado(e, { status: 200, json: { sucesso: true, estado: 0, resposta: "OK", referencia: "123456789", valor: "14.99000", entidade: "12345" } }, AGORA);
  assert.ok(lido.ok && lido.emitida.entidade === "12345" && lido.emitida.referencia === "123456789");
  assert.deepEqual(lerCriado(e, { status: 200, json: { sucesso: false, estado: -10, resposta: "Chave de API inválida." } }, AGORA),
    { ok: false, codigo: "200 Chave de API inválida." });

  const w = { ...e, metodo: "mbway" as const };
  const pw = pedidoCriar(w, { api: "demo-1" }, "912345678", AGORA)!;
  assert.equal(pw.url, "https://sandbox.eupago.pt/api/v1.02/mbway/create");
  assert.equal(pw.cabecalhos?.Authorization, "ApiKey demo-1");
  assert.deepEqual(pw.corpo?.payment, { identifier: ID, amount: { value: 14.99, currency: "EUR" }, customerPhone: "912345678", countryCode: "+351" });
  const lw = lerCriado(w, { status: 201, json: { transactionStatus: "Success", transactionID: "fc4740349d5b350eca08fa5e503fa0aa", reference: "2914983" } }, AGORA);
  assert.ok(lw.ok && lw.emitida.referencia === "2914983" && lw.emitida.entidade === null);
  assert.equal(lerCriado(w, { status: 401, json: { transactionStatus: "Rejected", code: "APIKEY_MISSING" } }, AGORA).ok, false);

  const emitida = { ...e, referencia: "123456789", entidade: "12345" };
  assert.deepEqual(pedidoConsulta(emitida, { api: "demo-1" }), {
    url: "https://sandbox.eupago.pt/clientes/rest_api/multibanco/info", metodo: "POST", corpo: { chave: "demo-1", referencia: "123456789", entidade: "12345" },
  });
  const info = { entidade: "12345", referencia: "123456789", identificador: ID, estado: "pendente", sucesso: true, resposta: "OK" };
  const est = (x: Record<string, unknown>) => estadoDaConsulta(emitida, { status: 200, json: { ...info, ...x } });
  assert.equal(est({}), "pendente");
  assert.equal(est({ estado: "paga" }), "pago");
  assert.equal(est({ estado: "expirada" }), "expirado");
  assert.equal(est({ estado: "reembolsada" }), "recusado");
  assert.equal(est({ estado: "paga", identificador: "LM000000000000" }), "erro");
  assert.equal(est({ estado: "paga", referencia: "999999999" }), "erro");
  assert.equal(est({ estado: "paga", sucesso: false }), "erro");
});

test("avisos: endereço do ifthenpay dentro do limite; número da encomenda do Eupago", () => {
  const base = "https://qudkjkowzydkkswdezxt.supabase.co/functions/v1/pagamentos-referencia";
  const ps = pedidosAtivarAviso({ backoffice: "1111-2222", multibanco: "AAA-1", mbway: "BBB-1", aviso: "a".repeat(48) }, base);
  assert.deepEqual(ps.map((p) => p.corpo?.paymentMethod), ["MB", "MBWAY"]);
  assert.ok(String(ps[0].corpo?.urlCb).length <= 300 && String(ps[0].corpo?.apKey).length <= 50);
  assert.deepEqual(pedidosAtivarAviso({ multibanco: "AAA-1", aviso: "x" }, base), []);
  const pago = { id: ID, referencia: "102087857", pedido_id: null, reembolso: false };
  assert.deepEqual(avisoEupago(new URLSearchParams({ identificador: ID, referencia: "102087857", chave_api: "x" }), null), pago);
  assert.deepEqual(avisoEupago(new URLSearchParams(), { transactions: { identifier: ID, reference: 102087857, status: "Paid" }, channel: { name: "x" } }), pago);
  assert.equal(avisoEupago(new URLSearchParams(), { transactions: [{ identifier: ID, status: "Refund" }] })?.reembolso, true);
  assert.equal(avisoEupago(new URLSearchParams({ identificador: "' or 1=1" }), { data: "cifrado" }), null);
  assert.deepEqual(avisoIfthenpay(new URLSearchParams({ orderId: ID, requestId: "5Qd8gtWLAEUJ6n0lkS5g" })), { id: ID, referencia: null, pedido_id: "5Qd8gtWLAEUJ6n0lkS5g", reembolso: false });
  assert.equal(avisoIfthenpay(new URLSearchParams({ orderId: "1887" })), null);
});

test("ifthenpay Multibanco: a lista dos pagamentos concluídos", () => {
  const e = o({ valor_cents: 1490, referencia: "000000291", entidade: "11990", pedido_id: "5Qd8gtWLAEUJ6n0lkS5g" });
  const k = { backoffice: "0000-0000-0000-0000", multibanco: "AAA-000001" };
  assert.deepEqual(pedidoPagamentos(e, k), { url: "https://api.ifthenpay.com/v2/payments/read", metodo: "POST", corpo: { boKey: k.backoffice, orderId: ID } });
  assert.equal(pedidoPagamentos(e, { multibanco: "AAA-000001" }), null);
  assert.equal(pedidoPagamentos({ ...e, modo: "teste" }, k), null);
  assert.equal(pedidoPagamentos({ ...e, metodo: "mbway" }, k), null);
  assert.equal(pedidoPagamentos({ ...e, fornecedor: "eupago" }, k), null);
  assert.equal(pedidoPagamentos({ ...e, referencia: null }, k), null);
  // O exemplo da documentação, com os nossos dados (o valor vem como número).
  const pago = { amount: 14.90, entity: "MB", fee: 0.52, netAmount: 14.38, orderId: ID, paymentDate: "22-12-2026 14:34:00", procDate: "20261222", reference: "000000291", requestId: "5Qd8gtWLAEUJ6n0lkS5g", subEntity: "AAA-000001" };
  const est = (payments: unknown, x: Record<string, unknown> = {}, http = 200) => estadoDosPagamentos(e, { status: http, json: { message: "OK", status: 200, payments, ...x } });
  assert.equal(est([pago]), "pago");
  assert.equal(est([{ ...pago, orderId: "LM000000000000" }, pago]), "pago");
  assert.equal(est([]), "pendente");
  assert.equal(est([{ ...pago, orderId: "LM000000000000" }]), "pendente", "o filtro deles não é prova");
  assert.equal(est([{ ...pago, amount: 0.01 }]), "erro");
  assert.equal(est([{ ...pago, reference: "999999999" }]), "erro");
  assert.equal(est([{ ...pago, reference: null }]), "erro");
  assert.equal(est([], { status: 403, message: "Invalid boKey" }), "erro");
  assert.equal(est(null), "erro");
  assert.equal(est([pago], {}, 500), "erro");
});
