import assert from "node:assert/strict";
import { test } from "node:test";
import { type AVerificar, aviso, type Deps, handle } from "./handler.ts";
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
  assert.deepEqual(f.log, ["emitida 12345 123456789"]);
});

test("criar: recusas da base de dados e do fornecedor", async () => {
  const f = falso({ criar: async () => ({ estado: "ja_tem", id: null, valor_cents: null, fornecedor: null, modo: null }) });
  assert.deepEqual(await handle(U, { acao: "criar", plano: "pro", periodo: "mensal", metodo: "multibanco" }, f.deps), { status: 409, corpo: { ok: false, erro: "ja_tem" } });
  for (const pedir of [async () => ({ status: 200, json: { sucesso: false, estado: -10 } }), async () => { throw new Error("timeout"); }]) {
    const g = falso({ pedir });
    assert.equal((await handle(U, { acao: "criar", plano: "pro", periodo: "mensal", metodo: "multibanco" }, g.deps)).status, 502);
    assert.deepEqual(g.log, ["sem erro"]);
  }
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
