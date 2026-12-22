import assert from "node:assert/strict";
import { test } from "node:test";
import { type AVerificar, aviso, type Deps, handle, ronda } from "./handler.ts";
import type { Pedido } from "../_shared/referencias.ts";

const U = { id: "00000000-0000-0000-0000-0000000000a1" };
const ID = "LM0123456789AB";
const EMITIDA: AVerificar = {
  id: ID, estado: "pendente", verificar: true, fornecedor: "eupago", metodo: "multibanco", modo: "real", valor_cents: 1499,
  entidade: "12345", referencia: "123456789", pedido_id: null, criado_em: "2026-12-22T12:00:00Z",
};
const info = (estado: string) => ({ status: 200, json: { sucesso: true, estado, referencia: "123456789", identificador: ID } });

function falso(x: Partial<Deps> = {}) {
  const log: string[] = [];
  const pedidos: Pedido[] = [];
  const deps: Deps = {
    base: "https://x.supabase.co/functions/v1/pagamentos-referencia", agora: () => Date.parse("2026-12-22T12:00:00Z"), allow: () => true,
    eSuperAdmin: async () => false,
    chaves: async (f) => (f === "eupago" ? { api: "k" } : { backoffice: "1", multibanco: "2", mbway: "3", aviso: "segredo-do-aviso" }),
    hashTelemovel: async () => "f".repeat(64), fecharCheckouts: async () => { log.push("checkouts"); },
    consultada: async () => { log.push("consultada"); }, aRever: async () => [ID], reembolso: async () => { log.push("reembolso"); return true; },
    guardarEndereco: async (u) => { log.push(`endereço ${u}`); },
    criar: async () => ({ estado: "ok", id: ID, valor_cents: 1499, fornecedor: "eupago", modo: "real" }),
    emitida: async (_i, e) => { log.push(`emitida ${e.entidade} ${e.referencia}`); return true; },
    semPagamento: async (_i, e) => { log.push(`sem ${e}`); },
    aVerificar: async (id, u) => { log.push(`ver ${u ?? "-"}`); return id === ID ? EMITIDA : null; },
    confirmar: async () => { log.push("confirmar"); return "pago"; },
    chaveAviso: async () => "segredo-do-aviso", marcarAviso: async (a) => { log.push(`aviso ${a}`); },
    pedir: async (p) => { pedidos.push(p); return info("paga"); },
    ...x,
  };
  return { deps, log, pedidos };
}
const Q = (o: Record<string, string>) => new URLSearchParams(o);

test("criar: valida, pede ao fornecedor e guarda a referência; sem sessão nada", async () => {
  const f = falso({ pedir: async () => ({ status: 200, json: { sucesso: true, estado: 0, referencia: "123456789", entidade: "12345", valor: "14.99" } }) });
  assert.equal((await handle(null, { acao: "criar" }, f.deps)).status, 401);
  assert.equal((await handle(U, { acao: "criar", plano: "max", periodo: "mensal", metodo: "multibanco" }, f.deps)).status, 400);
  assert.equal((await handle(U, { acao: "criar", plano: "pro", periodo: "mensal", metodo: "mbway", telemovel: "212345678" }, f.deps)).corpo.erro, "telemovel");
  assert.deepEqual(f.log, []);
  assert.deepEqual((await handle(U, { acao: "criar", plano: "pro", periodo: "mensal", metodo: "multibanco" }, f.deps)).corpo, { ok: true, id: ID });
  assert.deepEqual(f.log, ["checkouts", "emitida 12345 123456789"]);
});

test("criar: recusas da base de dados e do fornecedor", async () => {
  const f = falso({ criar: async () => ({ estado: "ja_tem", id: null, valor_cents: null, fornecedor: null, modo: null }) });
  assert.deepEqual(await handle(U, { acao: "criar", plano: "pro", periodo: "mensal", metodo: "multibanco" }, f.deps), { status: 409, corpo: { ok: false, erro: "ja_tem" } });
  for (const pedir of [async () => ({ status: 200, json: { sucesso: false, estado: -10 } }), async () => { throw new Error("timeout"); }]) {
    const g = falso({ pedir });
    assert.equal((await handle(U, { acao: "criar", plano: "pro", periodo: "mensal", metodo: "multibanco" }, g.deps)).status, 502);
    assert.deepEqual(g.log, ["checkouts", "sem erro"]);
  }
  // O Stripe em baixo não impede de criar a referência.
  const h = falso({ fecharCheckouts: async () => { throw new Error("stripe"); }, pedir: async () => ({ status: 200, json: { sucesso: true, referencia: "1", entidade: "12345", valor: "14.99" } }) });
  assert.equal((await handle(U, { acao: "criar", plano: "pro", periodo: "mensal", metodo: "multibanco" }, h.deps)).status, 200);
});

test("MB WAY sem resposta a tempo: fica incerto, e o aviso ainda o confirma", async () => {
  const mb = { acao: "criar", plano: "pro", periodo: "mensal", metodo: "mbway", telemovel: "912345678" };
  for (const pedir of [async () => { throw new Error("timeout"); }, async () => ({ status: 502, json: "Bad gateway" }), async () => ({ status: 200, json: "<html>" })]) {
    const f = falso({ pedir });
    assert.deepEqual((await handle(U, mb, f.deps)).corpo, { ok: true, id: ID, incerto: true });
    assert.deepEqual(f.log, ["checkouts", "sem incerto"]);
  }
  // Recusa clara: não há dúvida, nada seguiu.
  const n = falso({ pedir: async () => ({ status: 401, json: { transactionStatus: "Rejected", code: "APIKEY_MISSING" } }) });
  assert.equal((await handle(U, mb, n.deps)).status, 502);
  assert.ok(n.log.includes("sem erro"));

  const incerto: AVerificar = { ...EMITIDA, metodo: "mbway", estado: "incerto", entidade: null, referencia: null };
  // Eupago: a referência do aviso só vale se a resposta deles trouxer o nosso número.
  const e = falso({ aVerificar: async () => incerto, pedir: async () => ({ status: 200, json: { sucesso: true, estado: "paga", referencia: "2914983", identificador: ID } }) });
  assert.equal(await aviso("eupago", Q({ identificador: ID, referencia: "2914983" }), null, e.deps), 200);
  assert.deepEqual(e.log, ["emitida null 2914983", "confirmar"]);
  const falsa = falso({ aVerificar: async () => incerto, pedir: async () => ({ status: 200, json: { sucesso: true, estado: "paga", referencia: "2914983", identificador: "LM000000000000" } }) });
  assert.equal(await aviso("eupago", Q({ identificador: ID, referencia: "2914983" }), null, falsa.deps), 503);
  assert.deepEqual(falsa.log, []);
  // ifthenpay: com a chave certa, pergunta-se pelo requestId do aviso.
  const i = falso({ aVerificar: async () => ({ ...incerto, fornecedor: "ifthenpay" }), pedir: async () => ({ status: 200, json: { RequestId: "abc123", Status: "000", Message: "Success" } }) });
  assert.equal(await aviso("ifthenpay", Q({ key: "segredo-do-aviso", orderId: ID, requestId: "abc123" }), null, i.deps), 200);
  assert.ok(i.log.includes("confirmar"));
  // "Já paguei" sem aviso: não há com que perguntar.
  const s = falso({ aVerificar: async () => incerto });
  assert.equal((await handle(U, { acao: "verificar", id: ID }, s.deps)).corpo.estado, "incerto");
  assert.equal(s.pedidos.length, 0);
});

test("ronda: pergunta pelos pedidos na hora; uma falha não pára os outros", async () => {
  const f = falso({ aRever: async () => ["LM0000000000A1", ID, ID], pedir: async () => info("pendente") });
  assert.equal(await ronda(f.deps), 3);
  assert.equal(f.log.filter((x) => x === "consultada").length, 2);
  let n = 0;
  const g = falso({ aRever: async () => [ID, ID], aVerificar: async () => { if (++n === 1) throw new Error("bd"); return EMITIDA; } });
  await ronda(g.deps);
  assert.ok(g.log.includes("confirmar"));
  // Sem resposta do fornecedor não conta como consultada (não deixa expirar).
  const h = falso({ pedir: async () => ({ status: 500, json: null }) });
  await ronda(h.deps);
  assert.ok(!h.log.includes("consultada"));
});

test("reembolso no Eupago: só com a confirmação deles, e só fica registado", async () => {
  const pago: Partial<Deps> = { aVerificar: async () => ({ ...EMITIDA, estado: "pago", verificar: false }) };
  const corpo = { transactions: { identifier: ID, status: "Refund" } };
  const f = falso({ ...pago, pedir: async () => info("reembolsada") });
  assert.equal(await aviso("eupago", Q({}), corpo, f.deps), 200);
  assert.deepEqual(f.log, ["reembolso"]);
  const g = falso({ ...pago, pedir: async () => info("paga") });
  assert.equal(await aviso("eupago", Q({}), corpo, g.deps), 200);
  assert.deepEqual(g.log, []);
  // Eupago em baixo, ou perguntado há segundos: voltam a avisar mais tarde.
  assert.equal(await aviso("eupago", Q({}), corpo, falso({ ...pago, pedir: async () => ({ status: 500, json: null }) }).deps), 503);
  const e = falso({ aVerificar: async () => ({ ...EMITIDA, estado: "pago", verificar: false, espera: true }) });
  assert.equal(await aviso("eupago", Q({}), corpo, e.deps), 503);
  assert.equal(e.pedidos.length, 0);
  assert.equal(await aviso("eupago", Q({ identificador: ID }), null, e.deps), 200);
});

test("verificar: só confirma quando o fornecedor diz que está paga, e só o dono", async () => {
  const f = falso();
  assert.deepEqual((await handle(U, { acao: "verificar", id: ID }, f.deps)).corpo, { ok: true, estado: "pago" });
  assert.deepEqual(f.log, [`ver ${U.id}`, "confirmar"]);
  for (const [resposta, estado] of [[info("pendente"), "pendente"], [{ status: 500, json: null }, "erro_consulta"]] as const) {
    const g = falso({ pedir: async () => resposta });
    assert.equal((await handle(U, { acao: "verificar", id: ID }, g.deps)).corpo.estado, estado);
    assert.ok(!g.log.includes("confirmar"));
  }
  assert.equal((await handle(U, { acao: "verificar", id: "LM000000000000" }, falso().deps)).status, 404);
});

test("aviso: um aviso falso nunca dá o plano; pago responde 200, por confirmar 503", async () => {
  // Diz "pago", mas o fornecedor diz que não.
  const f = falso({ pedir: async () => info("pendente") });
  assert.equal(await aviso("eupago", Q({ identificador: ID, valor: "14.99" }), null, f.deps), 503);
  assert.equal(await aviso("eupago", Q({}), { transactions: { identifier: ID, status: "Paid" } }, f.deps), 503);
  assert.ok(!f.log.includes("confirmar"));
  const g = falso();
  assert.equal(await aviso("eupago", Q({ identificador: ID }), null, g.deps), 200);
  assert.ok(g.log.includes("confirmar"));
  assert.equal(await aviso("eupago", Q({ identificador: "x" }), null, g.deps), 400);
  assert.equal(await aviso("eupago", Q({ identificador: "LM000000000000" }), null, g.deps), 404);
  // Repetido: já está pago, não se volta a perguntar.
  const h = falso({ aVerificar: async () => ({ ...EMITIDA, estado: "pago", verificar: false }) });
  assert.equal(await aviso("eupago", Q({ identificador: ID }), null, h.deps), 200);
  assert.equal(h.pedidos.length, 0);
  // Verificado há segundos: volta a tentar mais tarde.
  const i = falso({ aVerificar: async () => ({ ...EMITIDA, verificar: false, espera: true }) });
  assert.equal(await aviso("eupago", Q({ identificador: ID }), null, i.deps), 503);
});

test("aviso do ifthenpay: exige a chave", async () => {
  const f = falso();
  assert.equal(await aviso("ifthenpay", Q({ key: "errada", orderId: ID }), null, f.deps), 403);
  assert.equal(await aviso("ifthenpay", Q({ orderId: ID }), null, f.deps), 403);
  assert.deepEqual(f.log, []);
  assert.equal(await aviso("ifthenpay", Q({ key: "segredo-do-aviso", orderId: ID }), null, f.deps), 200);
  assert.equal(await aviso("ifthenpay", Q({ key: "", orderId: ID }), null, falso({ chaves: async () => ({}) }).deps), 403);
});

test("Super Admin: simular só em teste; ativar o aviso só com o OK de todos", async () => {
  assert.equal((await handle(U, { acao: "admin_simular", id: ID }, falso().deps)).status, 403);
  const adm = { eSuperAdmin: async () => true };
  assert.deepEqual(await handle(U, { acao: "admin_simular", id: ID }, falso(adm).deps), { status: 403, corpo: { ok: false, erro: "modo" } });
  const t = falso({ ...adm, aVerificar: async () => ({ ...EMITIDA, modo: "teste" }) });
  assert.equal((await handle(U, { acao: "admin_simular", id: ID }, t.deps)).corpo.estado, "pago");
  const ok = falso({ ...adm, pedir: async () => ({ status: 200, json: "OK: Callback is activated with success" }) });
  assert.equal((await handle(U, { acao: "admin_aviso" }, ok.deps)).status, 200);
  assert.deepEqual(ok.log, ["aviso true"]);
  let n = 0;
  const meio = falso({ ...adm, pedir: async () => ({ status: 200, json: ++n === 1 ? "OK: x" : "Error: key" }) });
  assert.equal((await handle(U, { acao: "admin_aviso" }, meio.deps)).status, 502);
  assert.deepEqual(meio.log, ["aviso false"]);
  assert.equal((await handle(U, { acao: "admin_aviso" }, falso({ ...adm, chaves: async () => ({ multibanco: "2" }) }).deps)).corpo.erro, "chaves");
});

test("ifthenpay Multibanco: basta uma das duas perguntas dizer que foi pago", async () => {
  const mb: AVerificar = { ...EMITIDA, fornecedor: "ifthenpay", pedido_id: "req1" };
  const ref = (status: string) => ({ status: 200, json: [{ requestId: "req1", orderId: ID, reference: "123456789", amount: "14.99", status }] });
  const pag = (...payments: unknown[]) => ({ status: 200, json: { message: "OK", status: 200, payments } });
  const meu = { orderId: ID, reference: "123456789", amount: 14.99, requestId: "req1" };
  const correr = async (a: unknown, b: unknown) => {
    const f = falso({
      aVerificar: async () => mb,
      pedir: async (p) => {
        const x = p.url.endsWith("/v2/payments/read") ? b : a;
        if (x === "falha") throw new Error("timeout");
        return x as { status: number; json: unknown };
      },
    });
    return [(await handle(U, { acao: "verificar", id: ID }, f.deps)).corpo.estado, f.log];
  };
  assert.deepEqual(await correr(ref("NOT_PAID"), pag(meu)), ["pago", ["confirmar"]]);
  assert.deepEqual(await correr("falha", pag(meu)), ["pago", ["confirmar"]]);
  assert.deepEqual(await correr(ref("PAID"), "falha"), ["pago", ["confirmar"]]);
  assert.deepEqual(await correr(ref("NOT_PAID"), pag()), ["pendente", ["consultada"]]);
  assert.deepEqual(await correr(ref("NOT_PAID"), pag({ ...meu, amount: 0.01 })), ["pendente", ["consultada"]]);
  assert.deepEqual(await correr("falha", pag()), ["erro_consulta", []]);
  assert.deepEqual(await correr("falha", "falha"), ["erro_consulta", []]);
});

test("aviso do ifthenpay: com a chave e o RequestId do pedido, confirma mesmo com a consulta atrasada", async () => {
  const mb: AVerificar = { ...EMITIDA, fornecedor: "ifthenpay", pedido_id: "req1" };
  const porPagar = async (p: Pedido) => (p.url.endsWith("/v2/payments/read")
    ? { status: 200, json: { message: "OK", status: 200, payments: [] } }
    : { status: 200, json: [{ requestId: "req1", orderId: ID, reference: "123456789", amount: "14.99", status: "NOT_PAID" }] });
  const tocar = async (q: Record<string, string>, x: Partial<AVerificar> = {}, d: Partial<Deps> = {}) => {
    const f = falso({ aVerificar: async () => ({ ...mb, ...x }), pedir: porPagar, ...d });
    return [await aviso("ifthenpay", Q({ orderId: ID, ...q }), null, f.deps), f.log.includes("confirmar")];
  };
  const certo = { key: "segredo-do-aviso", requestId: "req1" };
  assert.deepEqual(await tocar(certo), [200, true]);
  assert.deepEqual(await tocar(certo, {}, { pedir: async () => { throw new Error("timeout"); } }), [200, true]);
  // Verificado há menos de 10 s (o piloto carregou em "Já paguei"): o aviso não se perde.
  assert.deepEqual(await tocar(certo, { verificar: false, espera: true }), [200, true]);
  assert.deepEqual(await tocar({ ...certo, key: "errada" }), [403, false]);
  assert.deepEqual(await tocar({ ...certo, requestId: "outro" }), [503, false]);
  assert.deepEqual(await tocar({ key: certo.key }), [503, false]);
  assert.deepEqual(await tocar(certo, { pedido_id: null }), [503, false]);
  assert.deepEqual(await tocar(certo, { modo: "teste" }), [503, false]);
  assert.deepEqual(await tocar(certo, { verificar: false, estado: "erro" }), [503, false]);
  assert.deepEqual(await tocar(certo, { verificar: false, estado: "pago" }), [200, false]);
  // MB WAY que o ifthenpay diz recusado: não se confirma.
  assert.deepEqual(await tocar(certo, { metodo: "mbway" }, { pedir: async () => ({ status: 200, json: { RequestId: "req1", Status: "020" } }) }), [200, false]);
  // O aviso do Eupago não traz segredo: continua a ser só campainha.
  const e = falso({ pedir: async () => info("pendente") });
  assert.equal(await aviso("eupago", Q({ identificador: ID, referencia: "123456789" }), null, e.deps), 503);
  assert.ok(!e.log.includes("confirmar"));
});
