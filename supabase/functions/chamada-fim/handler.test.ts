import assert from "node:assert/strict";
import { createHmac } from "node:crypto";
import { test } from "node:test";
import { acerto } from "../_shared/chamada-elevenlabs.ts";
import { baseFalsa, conversaLida, CONVERSA, deps as depsLinha, doSite, elevenLabsFalsa, CHAMADA, registos, SEGREDO_WEBHOOK } from "../chamada/falsos.ts";
import { handle as linha } from "../chamada/handler.ts";
import { type Deps, handle } from "./handler.ts";

// Conversas, segredos e números inventados.
const AGORA = 1_798_150_320;
const aviso = (data: unknown = conversaLida(), type = "post_call_transcription") => ({ type, event_timestamp: AGORA, data });

function pedido(corpo: unknown, op: { t?: number; segredo?: string; cabecalho?: string | null; enviado?: string } = {}) {
  const texto = typeof corpo === "string" ? corpo : JSON.stringify(corpo);
  const t = op.t ?? AGORA;
  const cabecalho = op.cabecalho !== undefined
    ? op.cabecalho
    : `t=${t},v0=${createHmac("sha256", op.segredo ?? SEGREDO_WEBHOOK).update(`${t}.${texto}`).digest("hex")}`;
  return new Request("https://projeto.example/functions/v1/chamada-fim", {
    method: "POST", body: op.enviado ?? texto, headers: cabecalho === null ? {} : { "ElevenLabs-Signature": cabecalho },
  });
}

function falso(mudar: Partial<Deps> = {}, b = baseFalsa()) {
  const liquidadas: unknown[] = [];
  const d: Deps = {
    segredo: async () => SEGREDO_WEBHOOK,
    async liquidar(c) {
      liquidadas.push(c);
      await b.rpc("servico")("liquidar_conversa", acerto(c));
    },
    agoraS: () => AGORA,
    ...mudar,
  };
  const enviar = async (req: Request) => {
    const r = await handle(req, d);
    return { status: r.status, corpo: await r.json() };
  };
  return { b, liquidadas, enviar };
}
const OK = { status: 200, corpo: { ok: true } };
const RECUSADO = { status: 401, corpo: { ok: false } };

test("aviso assinado: acerta a conversa com o que lá vem", async () => {
  const f = falso();
  const data = conversaLida({ transcript: [{ role: "agent", message: "Os médios", original_message: "Os médios gastaram.", interrupted: true }, { role: "user", message: "Vou jantar." }] });
  assert.deepEqual(await f.enviar(pedido(aviso(data))), OK);
  assert.deepEqual(f.liquidadas, [{ conversa: CONVERSA, estado: "done", segundos: 312, custo_usd: 0.416, ouvido: "Os médios", fala: "Vou jantar.", antes: "Os médios" }]);
});

test("assinatura em falta, errada, antiga, do futuro ou com o corpo mudado: 401 e nada muda", async () => {
  const f = falso();
  const mudado = JSON.stringify(aviso(conversaLida({}, { call_duration_secs: 1 })));
  for (const [nome, req] of Object.entries({
    "em falta": pedido(aviso(), { cabecalho: null }),
    vazia: pedido(aviso(), { cabecalho: "" }),
    "outra forma": pedido(aviso(), { cabecalho: "Bearer x" }),
    "de outro segredo": pedido(aviso(), { segredo: "wsec_de_outra_conta_0000" }),
    antiga: pedido(aviso(), { t: AGORA - 301 }),
    "do futuro": pedido(aviso(), { t: AGORA + 301 }),
    "corpo mudado": pedido(aviso(), { enviado: mudado }),
  })) assert.deepEqual(await f.enviar(req), RECUSADO, nome);
  assert.deepEqual(f.liquidadas, []);
});

test("sem assinatura nem se lê o corpo; sem segredo configurado ninguém passa", async () => {
  const req = pedido(aviso(), { cabecalho: null });
  await falso().enviar(req);
  assert.equal(req.bodyUsed, false);
  const f = falso({ segredo: async () => null });
  assert.deepEqual(await f.enviar(pedido(aviso())), RECUSADO);
  assert.deepEqual(await f.enviar(pedido(aviso(), { segredo: "null" })), RECUSADO);
  assert.deepEqual(f.liquidadas, []);
});

test("aviso repetido: 200 das duas vezes e conta uma só; passados 5 minutos já não entra", async () => {
  const f = falso();
  f.b.estado = "terminada";
  f.b.conversas.set(CONVERSA, { liquidada: false, segundos: 0, apagada: false });
  const mesmo = pedido(aviso());
  const copia = mesmo.clone();
  assert.deepEqual(await f.enviar(mesmo), OK);
  assert.deepEqual(await f.enviar(copia), OK);
  assert.equal(f.b.gasto, 312);
  assert.equal(f.b.estado, "liquidada");
  const tarde = falso({ agoraS: () => AGORA + 600 });
  assert.deepEqual(await tarde.enviar(pedido(aviso())), RECUSADO);
});

test("'fechar' antes ou depois do aviso, ou sem ele: a chamada acaba igual", async () => {
  const LIGAR = {
    acao: "ligar", sessao: "00000000-0000-4000-8000-0000000000b1", lingua: "pt-PT", valores: [{ ref: "volta_7", texto: "volta 7: 1:31,400", especialista: null }],
    notas: "", participantes: [], abertura: "Olá.", aviso: "2026-12-24",
  };
  const correr = async (ordem: ("fechar" | "aviso" | "ronda")[]) => {
    const f = falso();
    const d = depsLinha(f.b, elevenLabsFalsa());
    assert.equal((await linha(doSite(LIGAR), d)).status, 200);
    f.b.estado = "aberta";
    for (const passo of ordem) {
      if (passo === "aviso") assert.deepEqual(await f.enviar(pedido(aviso())), OK);
      if (passo === "fechar") assert.equal((await linha(doSite({ acao: "fechar", chamada: CHAMADA }), d)).status, 200);
      if (passo === "ronda") {
        f.b.porAcertar.push({ conversa: CONVERSA, acao: "ler", idade_s: 400, com_falas: true });
        await linha(new Request("https://projeto.example/functions/v1/chamada/ronda", { method: "POST" }), d);
      }
    }
    return { estado: f.b.estado, gasto: f.b.gasto, reservado: f.b.reservado };
  };
  const certo = { estado: "liquidada", gasto: 312, reservado: 0 };
  assert.deepEqual(await correr(["fechar", "aviso"]), certo);
  assert.deepEqual(await correr(["aviso", "fechar"]), certo);
  assert.deepEqual(await correr(["fechar", "ronda"]), certo);
  assert.deepEqual(await correr(["fechar", "aviso", "ronda", "aviso", "fechar"]), certo);
});

test("assinado mas sem interesse ou com outra forma: 200, nada muda e fica para a ronda", async (t) => {
  const escrito = registos(t);
  const f = falso();
  const corpos: unknown[] = [
    aviso(conversaLida(), "post_call_audio"), aviso(conversaLida(), "call_initiation_failure"), aviso(null), aviso({ conversation_id: CONVERSA }),
    aviso(conversaLida({ status: "processing" })), aviso(conversaLida({ status: "in-progress" })), aviso(conversaLida({ status: "apaga tudo" })),
    aviso(conversaLida({}, { call_duration_secs: "muitos" })), aviso(conversaLida({ conversation_id: { $ne: null } })),
    {}, [], null, 3, "isto não é JSON", "",
  ];
  for (const c of corpos) assert.deepEqual(await f.enviar(pedido(c)), OK, JSON.stringify(c)?.slice(0, 80));
  assert.deepEqual(f.liquidadas, []);
  assert.doesNotMatch(escrito.join("\n"), new RegExp(`${CONVERSA}|${SEGREDO_WEBHOOK}|tempo`));
});

test("uma conversa que a base não conhece: 200 (não vale a pena repetirem)", async () => {
  const f = falso();
  assert.deepEqual(await f.enviar(pedido(aviso())), OK);
  assert.equal(f.liquidadas.length, 1);
  assert.equal(f.b.estado, null);
});

test("só a base em baixo dá 500, sem pormenores", async (t) => {
  const escrito = registos(t);
  const cair = () => Promise.reject(new Error(`ligação a db.example falhou: ${CONVERSA}`));
  for (const mudar of [{ segredo: cair }, { liquidar: cair }]) {
    assert.deepEqual(await falso(mudar).enviar(pedido(aviso())), { status: 500, corpo: { ok: false } });
  }
  assert.deepEqual(escrito, ["chamada-fim: base de dados erro", "chamada-fim: base de dados erro"]);
});

test("corpo acima de 1 MB: 413; só POST", async () => {
  const f = falso();
  assert.equal((await f.enviar(pedido(aviso({ x: "a".repeat(1024 * 1024) })))).status, 413);
  assert.equal((await f.enviar(new Request("https://projeto.example/functions/v1/chamada-fim"))).status, 405);
  assert.deepEqual(f.liquidadas, []);
});
