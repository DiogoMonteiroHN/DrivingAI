import assert from "node:assert/strict";
import { test } from "node:test";
import { lerAberta, lerDisponibilidade, lerEstado, pedidos } from "./conversa-pedidos.ts";

const ID = "00000000-0000-4000-8000-00000000000a";
const ROTA = "/pt/conta/sessoes/00000000-0000-4000-8000-000000000001/debrief/conversa";
const json = (o: unknown, status = 200) => new Response(JSON.stringify(o), { status, headers: { "content-type": "application/json" } });
const rota = (r: () => Response | Promise<Response>) => {
  const feitos: { url: string; init?: RequestInit }[] = [];
  const p = pedidos(ROTA, async (url, init) => {
    feitos.push({ url: String(url), init });
    return r();
  });
  return { p, feitos };
};

test("disponibilidade: só o que se percebe; rota que não existe ou avariada vale como não haver", async () => {
  const pode = { disponivel: true, minutos_restantes: 30, max_s: 600 };
  assert.deepEqual(lerDisponibilidade({ ...pode, extra: 1 }), pode);
  assert.deepEqual(lerDisponibilidade({ disponivel: false, motivo: "em_curso", minutos_restantes: 9, max_s: 0, chamada_por_terminar: ID }),
    { disponivel: false, motivo: "em_curso", minutos_restantes: 9, max_s: 0, chamada_por_terminar: ID });
  for (const x of [null, [], "a", {}, { disponivel: "sim" }, { disponivel: false }, { disponivel: false, motivo: "outro" }]) assert.equal(lerDisponibilidade(x), null);
  assert.deepEqual(await rota(() => json(pode)).p.disponibilidade(), pode);
  assert.equal(await rota(() => new Response("<html>não encontrado</html>", { status: 404 })).p.disponibilidade(), null);
  assert.equal(await rota(() => new Response("<html></html>")).p.disponibilidade(), null);
  assert.equal(await rota(() => Promise.reject(new TypeError("sem rede"))).p.disponibilidade(), null);
});

test("estado: deita fora falas e decisões que não são do contrato", async () => {
  const s = lerEstado({
    estado: "aberta", resta_s: 412.5, falas: [
      { papel: "engenheiro", especialista: "pneus", texto: "Médios: 2,1% de desgaste por volta." },
      { papel: "engenheiro", especialista: "cozinheiro", texto: "Boas." },
      { papel: "sistema", texto: "x" }, { papel: "piloto", texto: 3 }, null,
    ],
    decisoes: [{ tipo: "alvo", texto: "1:23" }, { tipo: "outro", texto: "x" }],
  });
  assert.deepEqual(s, {
    estado: "aberta", resta_s: 412.5,
    falas: [{ papel: "engenheiro", especialista: "pneus", texto: "Médios: 2,1% de desgaste por volta." }, { papel: "engenheiro", especialista: null, texto: "Boas." }],
    decisoes: [{ tipo: "alvo", texto: "1:23" }],
  });
  for (const x of [null, {}, { estado: "outro", falas: [] }, { estado: "aberta" }]) assert.equal(lerEstado(x), null);
  const r = rota(() => json({ estado: "terminada", resta_s: 0, falas: [], decisoes: [] }));
  await r.p.estado(ID);
  assert.equal(r.feitos[0].url, `${ROTA}?chamada=${ID}`);
});

test("ligar: sem bilhete, sem id ou sem tempo não é uma conversa aberta", async () => {
  const boa = { ok: true, chamada: ID, token: "bilhete-sintetico", conversa: "conv_sintetica", max_s: 600, participantes: [{ especialista: "pneus", voz_id: "v" }] };
  assert.deepEqual(lerAberta(boa), boa);
  for (const muda of [{ token: "" }, { chamada: "x" }, { max_s: 0 }, { ok: "sim" }]) assert.equal(lerAberta({ ...boa, ...muda }), null);
  const r = rota(() => json(boa));
  assert.deepEqual(await r.p.pedir({ acao: "ligar", lingua: "pt-PT", aviso: "v" }), boa);
  assert.deepEqual(JSON.parse(String(r.feitos[0].init?.body)), { acao: "ligar", lingua: "pt-PT", aviso: "v" });
  assert.equal(r.feitos[0].init?.keepalive, undefined);
  assert.deepEqual(await rota(() => json({ ok: true })).p.pedir({ acao: "religar", chamada: ID }), { ok: false, erro: "falhou" });
});

test("recusas e falhas: o código certo, e fechar com keepalive", async () => {
  const pedir = (r: () => Response | Promise<Response>) => rota(r).p.pedir({ acao: "religar", chamada: ID });
  assert.deepEqual(await pedir(() => json({ ok: false, erro: "em_curso", chamada: ID }, 409)), { ok: false, erro: "em_curso", chamada: ID });
  assert.deepEqual(await pedir(() => json({ ok: false, erro: "constructor" }, 500)), { ok: false, erro: "falhou" });
  assert.deepEqual(await pedir(() => new Response("avaria", { status: 502 })), { ok: false, erro: "falhou" });
  assert.deepEqual(await pedir(() => Promise.reject(new TypeError("sem rede"))), { ok: false, erro: "rede" });
  const f = rota(() => json({ ok: true }));
  assert.deepEqual(await f.p.pedir({ acao: "fechar", chamada: ID }), { ok: true });
  assert.equal(f.feitos[0].init?.keepalive, true);
  assert.ok(f.feitos[0].init?.signal, "sem resposta não fica à espera para sempre");
});
