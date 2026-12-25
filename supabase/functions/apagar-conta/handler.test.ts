// node --experimental-strip-types --test supabase/functions/apagar-conta/handler.test.ts
// O Stripe, o Storage, a base de dados e o Auth são simulados: nada sai daqui.
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Bucket, confirmacaoCerta, type Deps, entrouEm, handle, SESSAO_RECENTE_MS, sessaoRecente, type Utilizador } from "./handler.ts";

const ID = "00000000-0000-0000-0000-0000000000a1";
const OUTRO = "00000000-0000-0000-0000-0000000000b2";
const AGORA = 1_800_000_000_000;
const recente = [{ method: "otp", timestamp: Math.floor(AGORA / 1000) - 60 }];
const SESSAO = "5e550000-0000-4000-8000-000000000001";
const eu = (o: Partial<Utilizador> = {}): Utilizador => ({ id: ID, amr: recente, sessao: SESSAO, aal: "aal1", tem2fa: false, ...o });

type Sub = { id: string; customer: string; status: string };
type Opcoes = {
  nome: string | null;
  cliente: string | null;
  guardada: string | null;
  subs: Sub[];
  abertas: string[];
  configurado: boolean;
  ficheiros: { bucket: string; nome: string }[];
  /** A API do Storage recusa a partir desta chamada (1 = a primeira). */
  storageFalhaEm: number;
  /** A API do Storage diz que sim mas não apaga. */
  storageNaoApaga: boolean;
  stripeFalhaCancelar: boolean;
  porPagina: number;
  cartoes: string[];
  /** O DELETE devolve 400 porque outro pedido já a cancelou (duplo clique). */
  jaCanceladaPorOutro: boolean;
  auth: "ok" | "nao_existe";
  allow: boolean;
};

function simulado(o: Partial<Opcoes> = {}) {
  const op: Opcoes = {
    nome: "ana_apaga", cliente: null, guardada: null, subs: [], abertas: [], configurado: true, ficheiros: [],
    storageFalhaEm: 0, storageNaoApaga: false, stripeFalhaCancelar: false, porPagina: 100, auth: "ok", allow: true, cartoes: [], jaCanceladaPorOutro: false, ...o,
  };
  const estado = {
    subs: op.subs.map((s) => ({ ...s })),
    abertas: [...op.abertas],
    cartoes: [...op.cartoes],
    ficheiros: op.ficheiros.map((f) => ({ ...f })),
    ordem: [] as string[],
    pedidosStripe: [] as string[],
    idsUsados: new Set<string>(),
    chamadasStorage: 0,
    apagado: false,
  };
  const deps: Deps = {
    allow: async (id) => (estado.idsUsados.add(id), op.allow),
    estado: async (id) => {
      estado.idsUsados.add(id);
      return { nomePublico: op.nome, cliente: op.cliente, subscricao: op.guardada, estadoSub: op.guardada ? "ativa" : null };
    },
    sessaoDeEntrada: async (id, s) => id === ID && s === SESSAO,
    stripeConfigurado: op.configurado,
    stripe: async (metodo, caminho) => {
      estado.pedidosStripe.push(`${metodo} ${caminho}`);
      estado.ordem.push("stripe");
      const u = new URL(`https://x${caminho}`);
      if (metodo === "GET" && u.pathname === "/v1/subscriptions") {
        assert.equal(u.searchParams.get("customer"), op.cliente, "só o cliente desta conta");
        const todas = estado.subs.filter((s) => s.customer === op.cliente);
        const depois = u.searchParams.get("starting_after");
        const inicio = depois ? todas.findIndex((s) => s.id === depois) + 1 : 0;
        const pagina = todas.slice(inicio, inicio + op.porPagina);
        return { status: 200, json: { data: pagina, has_more: inicio + op.porPagina < todas.length } };
      }
      if (metodo === "GET" && u.pathname.startsWith("/v1/subscriptions/")) {
        const s = estado.subs.find((x) => x.id === decodeURIComponent(u.pathname.split("/").pop()!));
        return s ? { status: 200, json: s } : { status: 404, json: { error: { code: "resource_missing" } } };
      }
      if (metodo === "GET" && u.pathname === "/v1/checkout/sessions") {
        return { status: 200, json: { data: estado.abertas.map((id) => ({ id, status: "open" })), has_more: false } };
      }
      if (metodo === "POST" && /^\/v1\/checkout\/sessions\/[^/]+\/expire$/.test(u.pathname)) {
        const id = decodeURIComponent(u.pathname.split("/")[4]);
        estado.abertas = estado.abertas.filter((x) => x !== id);
        return { status: 200, json: { id, status: "expired" } };
      }
      if (metodo === "GET" && u.pathname === "/v1/payment_methods") {
        assert.equal(u.searchParams.get("customer"), op.cliente);
        return { status: 200, json: { data: estado.cartoes.map((id) => ({ id })), has_more: false } };
      }
      if (metodo === "POST" && /^\/v1\/payment_methods\/[^/]+\/detach$/.test(u.pathname)) {
        const id = decodeURIComponent(u.pathname.split("/")[3]);
        estado.cartoes = estado.cartoes.filter((x) => x !== id);
        return { status: 200, json: { id } };
      }
      if (metodo === "DELETE" && u.pathname.startsWith("/v1/subscriptions/")) {
        if (op.stripeFalhaCancelar) return { status: 500, json: null };
        if (op.jaCanceladaPorOutro) {
          for (const x of estado.subs) x.status = "canceled";
          return { status: 400, json: { error: { code: "resource_missing" } } };
        }
        assert.equal(u.searchParams.get("prorate"), "false", "sem acerto proporcional (nada de crédito/reembolso)");
        assert.equal(u.searchParams.get("invoice_now"), "false", "sem fatura final");
        const s = estado.subs.find((x) => x.id === decodeURIComponent(u.pathname.split("/").pop()!));
        if (!s) return { status: 404, json: null };
        s.status = "canceled";
        return { status: 200, json: s };
      }
      throw new Error(`pedido ao Stripe inesperado: ${metodo} ${caminho}`);
    },
    preparar: async (id) => {
      estado.idsUsados.add(id);
      estado.ordem.push("preparar");
      return { equipas: [] };
    },
    ficheiros: async (id, limite) => {
      estado.idsUsados.add(id);
      return estado.ficheiros.filter((f) => f.nome.startsWith(`${id}/`)).slice(0, limite);
    },
    apagarFicheiros: async (bucket, nomes) => {
      estado.chamadasStorage++;
      estado.ordem.push("storage");
      if (op.storageFalhaEm && estado.chamadasStorage >= op.storageFalhaEm) return false;
      if (op.storageNaoApaga) return true;
      estado.ficheiros = estado.ficheiros.filter((f) => !(f.bucket === bucket && nomes.includes(f.nome)));
      return true;
    },
    apagarUtilizador: async (id) => {
      estado.idsUsados.add(id);
      estado.ordem.push("auth");
      estado.apagado = true;
      return op.auth;
    },
    agora: () => AGORA,
  };
  return { deps, estado, op };
}

const muitos = (n: number, bucket: Bucket, dono = ID) =>
  Array.from({ length: n }, (_, i) => ({ bucket, nome: `${dono}/s/${String(i).padStart(5, "0")}.zst` }));

test("sessão recente: amr do JWT, 15 minutos", () => {
  assert.equal(entrouEm(null), null);
  assert.equal(entrouEm([{ method: "otp", timestamp: 10 }, { method: "totp", timestamp: 20 }]), 10_000, "o totp não é uma entrada");
  assert.equal(entrouEm([{ method: "otp", timestamp: 10 }, { method: "magiclink", timestamp: 20 }]), 20_000);
  assert.ok(sessaoRecente(recente, AGORA));
  const velho = [{ method: "otp", timestamp: Math.floor((AGORA - SESSAO_RECENTE_MS) / 1000) - 1 }];
  assert.ok(!sessaoRecente(velho, AGORA));
  assert.ok(!sessaoRecente([{ method: "otp", timestamp: Math.floor(AGORA / 1000) + 3600 }], AGORA), "no futuro não conta");
  assert.ok(!sessaoRecente("x", AGORA));
  assert.ok(!sessaoRecente([{ method: "otp", timestamp: "1" }], AGORA));
});

test("confirmação: o nome público (sem maiúsculas nem espaços à volta) ou a palavra sem perfil", () => {
  assert.ok(confirmacaoCerta("  Ana_Apaga ", "ana_apaga"));
  assert.ok(!confirmacaoCerta("ana", "ana_apaga"));
  assert.ok(!confirmacaoCerta("APAGAR", "ana_apaga"), "com perfil, a palavra não serve");
  assert.ok(!confirmacaoCerta("", null));
  assert.ok(confirmacaoCerta("apagar", null));
  assert.ok(confirmacaoCerta("DELETE", null));
});

test("recusas antes de mexer em seja o que for", async () => {
  const casos: [Utilizador | null, unknown, Partial<Opcoes>, number, string | undefined][] = [
    [null, { confirmacao: "ana_apaga" }, {}, 401, "sessao"],
    [eu({ id: "nao-e-uuid" }), { confirmacao: "ana_apaga" }, {}, 401, "sessao"],
    [eu(), null, {}, 400, "pedido"],
    [eu(), { confirmacao: "x".repeat(81) }, {}, 400, "pedido"],
    [eu(), { confirmacao: "ana_apaga" }, { allow: false }, 429, "muitas"],
    [eu({ tem2fa: true, aal: "aal1" }), { confirmacao: "ana_apaga" }, {}, 403, "dois_passos"],
    [eu({ amr: [{ method: "otp", timestamp: Math.floor(AGORA / 1000) - 3600 }] }), { confirmacao: "ana_apaga" }, {}, 403, "reentrar"],
    [eu({ amr: undefined }), { confirmacao: "ana_apaga" }, {}, 403, "reentrar"],
    // Sessão de um PC ligado (ou já terminada), sem id, e palavra-passe (não existe no produto).
    [eu({ sessao: "5e550000-0000-4000-8000-00000000000a" }), { confirmacao: "ana_apaga" }, {}, 403, "reentrar"],
    [eu({ sessao: undefined }), { confirmacao: "ana_apaga" }, {}, 403, "reentrar"],
    [eu({ amr: [{ method: "password", timestamp: Math.floor(AGORA / 1000) - 5 }] }), { confirmacao: "ana_apaga" }, {}, 403, "reentrar"],
    // Sessão antiga + 2FA inscrito agora (sessão roubada): o totp não é uma entrada.
    [eu({ tem2fa: true, aal: "aal2", amr: [{ method: "otp", timestamp: Math.floor(AGORA / 1000) - 3 * 86400 }, { method: "totp", timestamp: Math.floor(AGORA / 1000) - 10 }] }),
      { confirmacao: "ana_apaga" }, {}, 403, "reentrar"],
    [eu(), { confirmacao: "outro_nome" }, {}, 400, "confirmacao"],
  ];
  for (const [u, corpo, o, status, erro] of casos) {
    const { deps, estado } = simulado({ cliente: "cus_A1", subs: [{ id: "sub_A1", customer: "cus_A1", status: "active" }],
      ficheiros: muitos(3, "laps"), ...o });
    const res = await handle(u, corpo, deps);
    assert.equal(res.status, status, JSON.stringify(res));
    assert.equal(res.corpo.erro, erro);
    assert.deepEqual(estado.ordem, [], `nada se fez (${erro})`);
    assert.equal(estado.ficheiros.length, 3);
    assert.ok(!estado.apagado);
  }
  // Com 2FA e aal2 passa.
  const { deps } = simulado();
  assert.equal((await handle(eu({ tem2fa: true, aal: "aal2" }), { confirmacao: "ana_apaga" }, deps)).status, 200);
});

test("caminho completo: cancela já, fecha pagamentos abertos, apaga ficheiros aos bocados e só depois a conta", async () => {
  const { deps, estado } = simulado({
    cliente: "cus_A1",
    subs: [
      { id: "sub_Ativa", customer: "cus_A1", status: "active" },
      { id: "sub_Velha", customer: "cus_A1", status: "canceled" },
      { id: "sub_Falhou", customer: "cus_A1", status: "past_due" },
      { id: "sub_DeOutro", customer: "cus_B2", status: "active" },
    ],
    abertas: ["cs_test_aberta1"],
    cartoes: ["pm_Cartao1", "pm_Cartao2"],
    ficheiros: [...muitos(1200, "laps"), ...muitos(30, "clips"), ...muitos(700, "telemetria"), ...muitos(5, "telemetria", OUTRO)],
  });
  const res = await handle(eu(), { confirmacao: "ANA_APAGA", user_id: OUTRO }, deps);
  assert.deepEqual(res, { status: 200, corpo: { ok: true } });
  const cancelados = estado.subs.filter((s) => s.status === "canceled").map((s) => s.id).sort();
  assert.deepEqual(cancelados, ["sub_Ativa", "sub_Falhou", "sub_Velha"]);
  assert.equal(estado.subs.find((s) => s.id === "sub_DeOutro")!.status, "active", "a subscrição de outro cliente não se toca");
  assert.equal(estado.pedidosStripe.filter((p) => p.startsWith("DELETE")).length, 2, "a já cancelada não se volta a cancelar");
  assert.ok(!estado.pedidosStripe.some((p) => /refund|credit_note|customers\/cus_[^/?]+$/.test(p)), "nada de reembolsos nem apagar o cliente");
  assert.deepEqual(estado.abertas, []);
  assert.deepEqual(estado.cartoes, [], "os cartões saem do cliente do Stripe");
  assert.deepEqual(estado.ficheiros.map((f) => f.nome.slice(0, 36)), Array(5).fill(OUTRO), "só ficam os do outro");
  assert.ok(estado.chamadasStorage >= 3, "aos bocados (500 de cada vez)");
  // Ordem: Stripe → preparar → Storage → Auth.
  const ultimo = (x: string) => estado.ordem.lastIndexOf(x);
  assert.ok(ultimo("stripe") < estado.ordem.indexOf("preparar"));
  assert.ok(estado.ordem.indexOf("preparar") < estado.ordem.indexOf("storage"));
  assert.equal(estado.ordem.at(-1), "auth");
  assert.deepEqual([...estado.idsUsados], [ID], "só o utilizador da sessão (o user_id do corpo é ignorado)");
});

test("subscrições em várias páginas e a guardada de outro cliente", async () => {
  const subs = Array.from({ length: 7 }, (_, i) => ({ id: `sub_P${i}`, customer: "cus_A1", status: "active" }));
  const { deps, estado } = simulado({
    cliente: "cus_A1", porPagina: 3, guardada: "sub_Orfa",
    subs: [...subs, { id: "sub_Orfa", customer: "cus_Z9", status: "trialing" }],
  });
  assert.equal((await handle(eu(), { confirmacao: "ana_apaga" }, deps)).status, 200);
  assert.ok(estado.subs.every((s) => s.status === "canceled"), JSON.stringify(estado.subs));
  assert.ok(estado.pedidosStripe.some((p) => p.includes("starting_after=sub_P2")));
});

test("sem chave do Stripe e com algo para cancelar: pára sem apagar nada", async () => {
  for (const o of [{ cliente: "cus_A1" }, { guardada: "sub_A1" }]) {
    const { deps, estado } = simulado({ ...o, configurado: false, ficheiros: muitos(2, "clips") });
    const res = await handle(eu(), { confirmacao: "ana_apaga" }, deps);
    assert.deepEqual(res.corpo, { ok: false, erro: "pagamentos" });
    assert.equal(res.status, 503);
    assert.deepEqual(estado.ordem, []);
    assert.equal(estado.ficheiros.length, 2);
  }
  // Sem nada no Stripe, a chave não faz falta.
  const { deps } = simulado({ configurado: false });
  assert.equal((await handle(eu(), { confirmacao: "ana_apaga" }, deps)).status, 200);
});

test("o Stripe falha ao cancelar: pára antes de apagar", async () => {
  const { deps, estado } = simulado({
    cliente: "cus_A1", subs: [{ id: "sub_A1", customer: "cus_A1", status: "active" }], stripeFalhaCancelar: true, ficheiros: muitos(2, "laps"),
  });
  const res = await handle(eu(), { confirmacao: "ana_apaga" }, deps);
  assert.equal(res.status, 502);
  assert.equal(res.corpo.erro, "stripe");
  assert.ok(!estado.ordem.includes("preparar") && !estado.ordem.includes("storage") && !estado.apagado);
});

test("o Storage falha a meio: a conta fica e repetir acaba sem voltar a cancelar", async () => {
  const s = simulado({
    cliente: "cus_A1", subs: [{ id: "sub_A1", customer: "cus_A1", status: "active" }],
    ficheiros: muitos(1100, "laps"), storageFalhaEm: 2,
  });
  const r1 = await handle(eu(), { confirmacao: "ana_apaga" }, s.deps);
  assert.equal(r1.status, 502);
  assert.equal(r1.corpo.erro, "ficheiros");
  assert.ok(!s.estado.apagado, "a conta não se apaga com ficheiros por apagar");
  assert.equal(s.estado.ficheiros.length, 600);
  // Repetir: o Storage já responde; o Stripe já está cancelado (não há segundo DELETE).
  s.op.storageFalhaEm = 0;
  const antes = s.estado.pedidosStripe.filter((p) => p.startsWith("DELETE")).length;
  const r2 = await handle(eu(), { confirmacao: "ana_apaga" }, s.deps);
  assert.equal(r2.status, 200);
  assert.equal(s.estado.ficheiros.length, 0);
  assert.equal(s.estado.pedidosStripe.filter((p) => p.startsWith("DELETE")).length, antes);
  assert.ok(s.estado.apagado);
});

test("o Storage diz que apagou mas não apagou: pára em vez de repetir para sempre", async () => {
  const { deps, estado } = simulado({ ficheiros: muitos(3, "clips"), storageNaoApaga: true });
  const res = await handle(eu(), { confirmacao: "ana_apaga" }, deps);
  assert.equal(res.corpo.erro, "ficheiros");
  assert.ok(estado.chamadasStorage <= 2);
  assert.ok(!estado.apagado);
});

test("um ficheiro fora da pasta do próprio nunca se apaga", async () => {
  const { deps, estado } = simulado();
  deps.ficheiros = async () => [{ bucket: "laps", nome: `${OUTRO}/s/1.zst` }];
  await assert.rejects(handle(eu(), { confirmacao: "ana_apaga" }, deps), /fora da pasta/);
  deps.ficheiros = async () => [{ bucket: "voz-cache", nome: `${ID}/x.ogg` }];
  await assert.rejects(handle(eu(), { confirmacao: "ana_apaga" }, deps), /fora da pasta/);
  deps.ficheiros = async () => [{ bucket: "laps", nome: `${ID}/../${OUTRO}/1.zst` }];
  await assert.rejects(handle(eu(), { confirmacao: "ana_apaga" }, deps), /fora da pasta/);
  assert.equal(estado.chamadasStorage, 0);
  assert.ok(!estado.apagado);
});

test("já apagado no Auth (pedido repetido) e conta sem perfil", async () => {
  const a = simulado({ auth: "nao_existe" });
  assert.equal((await handle(eu(), { confirmacao: "ana_apaga" }, a.deps)).status, 200);
  const semPerfil = simulado({ nome: null });
  assert.equal((await handle(eu(), { confirmacao: "ana_apaga" }, semPerfil.deps)).corpo.erro, "confirmacao");
  assert.equal((await handle(eu(), { confirmacao: "Apagar" }, semPerfil.deps)).status, 200);
});

test("o Auth falha uma vez (outra escrita ao mesmo tempo na base de dados): tenta outra vez, e só outra", async () => {
  for (const [falhas, status, vezes] of [[1, 200, 2], [2, 500, 2]] as const) {
    const { deps, estado } = simulado();
    const auth = deps.apagarUtilizador;
    let pedidos = 0;
    deps.apagarUtilizador = async (id) => {
      if (++pedidos <= falhas) throw new Error("unexpected_failure");
      return auth(id);
    };
    assert.equal((await handle(eu(), { confirmacao: "ana_apaga" }, deps)).status, status);
    assert.equal(pedidos, vezes);
    assert.equal(estado.apagado, status === 200);
  }
});

test("duplo clique: o outro pedido já cancelou, este segue", async () => {
  const { deps, estado } = simulado({ cliente: "cus_A1", subs: [{ id: "sub_A1", customer: "cus_A1", status: "active" }], jaCanceladaPorOutro: true });
  assert.equal((await handle(eu(), { confirmacao: "ana_apaga" }, deps)).status, 200);
  assert.ok(estado.apagado);
});

test("depois do Stripe, uma falha diz 'ficou a meio'; um envio da app durante o apagamento também se apaga", async () => {
  const a = simulado({ cliente: "cus_A1", subs: [{ id: "sub_A1", customer: "cus_A1", status: "active" }] });
  a.deps.preparar = async () => { throw new Error("rpc"); };
  const r = await handle(eu(), { confirmacao: "ana_apaga" }, a.deps);
  assert.equal(r.corpo.erro, "ficheiros");
  assert.ok(!a.estado.apagado);
  // A app envia uma volta já depois da última passagem e antes do Auth.
  const b = simulado({ ficheiros: muitos(2, "laps") });
  const auth = b.deps.apagarUtilizador;
  b.deps.apagarUtilizador = async (id) => {
    b.estado.ficheiros.push({ bucket: "laps", nome: `${ID}/s/tardio.zst` });
    return auth(id);
  };
  assert.equal((await handle(eu(), { confirmacao: "ana_apaga" }, b.deps)).status, 200);
  assert.deepEqual(b.estado.ficheiros, []);
});
