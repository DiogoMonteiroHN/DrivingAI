import assert from "node:assert/strict";
import { test } from "node:test";
import { configAgente } from "../_shared/chamada-agente.ts";
import { type ConfigServidor, STATUS_ERRO } from "../_shared/chamada-tipos.ts";
import {
  BASE, baseFalsa, BILHETE, CHAMADA, CHAVE, conversaLida, CONVERSA, deps, doSite, elevenLabsFalsa, JWT_ADMIN, JWT_PILOTO, PILOTO,
  registos, SEGREDO_WEBHOOK, TOKEN_SITE, VOZES,
} from "./falsos.ts";
import { handle } from "./handler.ts";

// Valores sintéticos: não são de nenhuma sessão real.
const LIGAR = {
  acao: "ligar", sessao: "00000000-0000-4000-8000-0000000000b1", lingua: "pt-PT",
  valores: [
    { ref: "volta_7", texto: "volta 7: 1:31,400", especialista: null },
    { ref: "desgaste_medios", texto: "médios: 2,1% por volta", especialista: "pneus" },
  ],
  notas: "Pista seca. A temperatura dos travões não ficou gravada.",
  participantes: ["pneus", "estratega"],
  abertura: "Olá. A tua melhor foi a [[volta_7]]. Começamos pelos pneus?",
  aviso: "2026-12-24",
};
const RELIGAR = { acao: "religar", chamada: CHAMADA };
const FECHAR = { acao: "fechar", chamada: CHAMADA };

type Base = Parameters<typeof baseFalsa>[0];
type El = Parameters<typeof elevenLabsFalsa>[0];
/** Um pedido do site, do princípio ao fim. */
async function pedir(corpo: unknown, op: { base?: Base; el?: El; cabecalhos?: Record<string, string>; deps?: Parameters<typeof deps>[2] } = {}) {
  const b = baseFalsa(op.base);
  const el = elevenLabsFalsa(op.el);
  const r = await handle(doSite(corpo, op.cabecalhos), deps(b, el, op.deps));
  return { b, el, r, corpo: await r.json() as Record<string, unknown> };
}
const falhar = (codigo: string) => () => { throw new Error(codigo); };

// ---- Ligar -----------------------------------------------------------------------------

test("ligar: pede, vê o saldo, tira o bilhete, liga a conversa e só depois responde", async () => {
  const ordem: string[] = [];
  const b = baseFalsa();
  const el = elevenLabsFalsa();
  const d = deps(b, el);
  const r = await handle(doSite(LIGAR), {
    ...d,
    rpc: (n, a) => (ordem.push(n), d.rpc(n, a)),
    pedir: ((u: string, i: RequestInit) => (ordem.push(new URL(u).pathname), el.pedir(u, i))) as typeof fetch,
  });
  assert.equal(r.status, 200);
  assert.equal(r.headers.get("Cache-Control"), "no-store");
  assert.deepEqual(await r.json(), {
    ok: true, chamada: CHAMADA, token: BILHETE, conversa: CONVERSA, max_s: 600,
    participantes: [{ especialista: "pneus", voz_id: VOZES.voz2 }, { especialista: "estratega", voz_id: VOZES.voz3 }],
  });
  assert.deepEqual(ordem, ["pedir_chamada", "config_chamada_servidor", "/v1/user/subscription", "/v1/convai/conversation/token", "ligar_conversa"]);
  assert.deepEqual(b.args("pedir_chamada"), [{
    p_user: PILOTO, p_sessao: LIGAR.sessao, p_lingua: "pt-PT", p_valores: LIGAR.valores, p_notas: LIGAR.notas,
    p_participantes: LIGAR.participantes, p_abertura: LIGAR.abertura, p_aviso: "2026-12-24",
  }]);
  assert.deepEqual(b.args("ligar_conversa"), [{ p_chamada: CHAMADA, p_conversa: CONVERSA }]);
  assert.equal(el.pedidos[1].caminho, "/v1/convai/conversation/token?agent_id=agent_sintetico01");
  assert.ok(el.pedidos.every((p) => p.chave === CHAVE));
});

test("ligar: uma recusa da base de dados sai com o código dela e nem se fala com a ElevenLabs", async () => {
  for (const erro of ["desligada", "plano", "idade", "tentativas", "limite_piloto", "teto", "sem_dados"] as const) {
    const x = await pedir(LIGAR, { base: { pedir_chamada: () => ({ ok: false, erro }) } });
    assert.equal(x.r.status, STATUS_ERRO[erro]);
    assert.deepEqual(x.corpo, { ok: false, erro });
    assert.deepEqual(x.b.nomes(), ["pedir_chamada"]);
    assert.equal(x.el.pedidos.length, 0);
  }
  const x = await pedir(LIGAR, { base: { pedir_chamada: () => ({ ok: false, erro: "em_curso", chamada: CHAMADA }) } });
  assert.equal(x.r.status, 409);
  assert.deepEqual(x.corpo, { ok: false, erro: "em_curso", chamada: CHAMADA });
});

const TOKEN = "GET /v1/convai/conversation/token";
const SALDO = "GET /v1/user/subscription";
const cair = () => Promise.reject(new TypeError("error sending request for url (https://api.elevenlabs.io/x)"));
const FALHAS: [string, { base?: Base; el?: El }, "falhou" | "sem_creditos"][] = [
  ["configuração em baixo", { base: { config_chamada_servidor: falhar("bd") } }, "falhou"],
  ["sem chave da ElevenLabs", { base: { config_chamada_servidor: () => ({ chave_elevenlabs: null }) } }, "falhou"],
  ["saldo igual à reserva", { el: { [SALDO]: { corpo: { character_count: 4000, character_limit: 10_000 } } } }, "sem_creditos"],
  ["conta sem créditos", { el: { [SALDO]: { corpo: { character_count: 10_100, character_limit: 10_000 } } } }, "sem_creditos"],
  ["saldo recusado", { el: { [SALDO]: { status: 401, corpo: { detail: CHAVE } } } }, "falhou"],
  ["saldo com outra forma", { el: { [SALDO]: { corpo: { creditos: "muitos" } } } }, "falhou"],
  ["ElevenLabs em baixo no saldo", { el: { [SALDO]: cair } }, "falhou"],
  ["bilhete recusado", { el: { [TOKEN]: { status: 422 } } }, "falhou"],
  ["bilhete com 500", { el: { [TOKEN]: { status: 500, corpo: "<html>" } } }, "falhou"],
  ["bilhete sem conversa", { el: { [TOKEN]: { corpo: { token: BILHETE } } } }, "falhou"],
  ["bilhete com um id estranho", { el: { [TOKEN]: { corpo: { token: BILHETE, conversation_id: "x'; drop table" } } } }, "falhou"],
  ["ElevenLabs em baixo no bilhete", { el: { [TOKEN]: cair } }, "falhou"],
  ["a conversa não se consegue ligar", { base: { ligar_conversa: falhar("bd") } }, "falhou"],
  ["um erro da base com pormenores", { base: { ligar_conversa: falhar(`https://db.example: ${CONVERSA}`) } }, "falhou"],
  ["a chamada já tinha terminado", { base: { ligar_conversa: () => ({ ok: false, motivo: "terminada" }) } }, "falhou"],
  ["ligar_conversa sem resposta", { base: { ligar_conversa: () => null } }, "falhou"],
];

test("ligar: cada falha antes do bilhete devolve a reserva, e o bilhete nunca sai", async (t) => {
  const escrito = registos(t);
  for (const [nome, op, erro] of FALHAS) {
    const x = await pedir(LIGAR, op);
    assert.equal(x.r.status, STATUS_ERRO[erro], nome);
    assert.deepEqual(x.corpo, { ok: false, erro }, nome);
    assert.deepEqual(x.b.args("terminar_chamada"), [{ p_user: PILOTO, p_chamada: CHAMADA, p_motivo: erro }], nome);
    assert.equal(x.b.reservado, 0, nome);
    assert.equal(x.b.estado, "sem_efeito", nome);
    // Nenhum pedido se repete: um bilhete pedido duas vezes eram duas conversas.
    assert.equal(new Set(x.el.linhas()).size, x.el.pedidos.length, nome);
  }
  // Os registos só têm códigos.
  assert.ok(escrito.length >= FALHAS.length);
  assert.doesNotMatch(escrito.join("\n"), new RegExp([CHAVE, BILHETE, CONVERSA, CHAMADA, PILOTO, "volta", "https", "drop"].join("|")));
});

test("ligar: se nem terminar se consegue, responde na mesma sem bilhete (a ronda devolve a reserva)", async (t) => {
  const escrito = registos(t);
  const x = await pedir(LIGAR, { base: { terminar_chamada: falhar("bd") }, el: { [TOKEN]: { status: 500 } } });
  assert.equal(x.r.status, 502);
  assert.deepEqual(x.corpo, { ok: false, erro: "falhou" });
  assert.match(escrito.join("\n"), /reserva por devolver bd/);
});

test("ligar: erros da base de dados no pedido", async (t) => {
  registos(t);
  for (const [codigo, status, erro] of [["22023", 400, "pedido"], ["42501", 403, "sem_permissao"], ["57014", 502, "falhou"]] as const) {
    const x = await pedir(LIGAR, { base: { pedir_chamada: falhar(codigo) } });
    assert.equal(x.r.status, status);
    assert.deepEqual(x.corpo, { ok: false, erro });
  }
});

// ---- Religar e fechar ------------------------------------------------------------------

test("religar: outra conversa na mesma chamada, com o tempo que resta", async () => {
  const x = await pedir(RELIGAR);
  assert.equal(x.r.status, 200);
  assert.equal(x.corpo.max_s, 412);
  assert.equal(x.corpo.conversa, CONVERSA);
  assert.deepEqual(x.b.args("retomar_chamada"), [{ p_user: PILOTO, p_chamada: CHAMADA }]);
  assert.deepEqual(x.b.nomes(), ["retomar_chamada", "config_chamada_servidor", "ligar_conversa"]);
});

test("religar: se falhar, a chamada fica como estava", async (t) => {
  registos(t);
  for (const [nome, op, erro] of FALHAS) {
    const x = await pedir(RELIGAR, op);
    assert.deepEqual(x.corpo, { ok: false, erro }, nome);
    assert.deepEqual(x.b.args("terminar_chamada"), [], nome);
  }
  const x = await pedir(RELIGAR, { base: { retomar_chamada: () => ({ ok: false, erro: "terminada" }) } });
  assert.equal(x.r.status, 409);
  assert.equal(x.el.pedidos.length, 0);
});

test("fechar: sempre 200 e repetível; só a base em baixo dá 502", async (t) => {
  registos(t);
  const b = baseFalsa();
  const d = deps(b, elevenLabsFalsa());
  await handle(doSite(LIGAR), d);
  for (let i = 0; i < 2; i++) {
    const r = await handle(doSite(FECHAR), d);
    assert.equal(r.status, 200);
    assert.deepEqual(await r.json(), { ok: true });
    assert.equal(b.estado, "terminada");
  }
  assert.deepEqual(b.args("terminar_chamada")[0], { p_user: PILOTO, p_chamada: CHAMADA, p_motivo: "piloto" });
  assert.equal((await pedir(FECHAR, { base: { terminar_chamada: () => ({ estado: "desconhecida" }) } })).r.status, 200);
  assert.equal((await pedir(FECHAR, { base: { terminar_chamada: falhar("bd") } })).r.status, 502);
});

// ---- Quem pode pedir -------------------------------------------------------------------

test("o piloto não consegue mandar valores dele: sem o código do site, nada se lê nem se chama", async () => {
  const casos: Record<string, string>[] = [
    { Authorization: `Bearer ${JWT_PILOTO}` }, { Authorization: "Bearer " }, { Authorization: TOKEN_SITE },
    { Authorization: `Bearer ${TOKEN_SITE}x` }, { Authorization: `Bearer ${TOKEN_SITE.slice(0, -1)}` }, { Authorization: "" },
  ];
  for (const cabecalhos of casos) {
    const b = baseFalsa();
    const el = elevenLabsFalsa();
    const req = doSite(LIGAR, cabecalhos);
    const r = await handle(req, deps(b, el));
    assert.equal(r.status, 403);
    assert.deepEqual(await r.json(), { ok: false, erro: "sem_permissao" });
    assert.equal(req.bodyUsed, false, "o corpo não se lê");
    assert.equal(b.chamou.length + el.pedidos.length, 0);
  }
  // Sem X-Piloto é a entrada do Super Admin: "ligar" não existe lá, nem com o código do site.
  for (const [jwt, status] of [[JWT_PILOTO, 403], [TOKEN_SITE, 403], [JWT_ADMIN, 400]] as const) {
    const b = baseFalsa();
    const r = await handle(new Request(`${BASE}/chamada`, { method: "POST", headers: { Authorization: `Bearer ${jwt}` }, body: JSON.stringify(LIGAR) }), deps(b, elevenLabsFalsa()));
    assert.equal(r.status, status);
    assert.ok(!b.nomes().includes("pedir_chamada"));
  }
});

test("sem SITE_SERVIDOR_TOKEN (ou curto demais) ninguém entra", async (t) => {
  registos(t);
  for (const segredoSite of [null, "", "curto"]) {
    const x = await pedir(LIGAR, { deps: { segredoSite }, cabecalhos: { Authorization: `Bearer ${segredoSite}` } });
    assert.equal(x.r.status, 502);
    assert.equal(x.b.chamou.length, 0);
  }
});

test("sessão inválida: 401; o Auth em baixo não é sessão inválida", async (t) => {
  registos(t);
  for (const jwt of ["", "jwt.de.ninguem", TOKEN_SITE]) {
    const x = await pedir(LIGAR, { cabecalhos: { "X-Piloto": jwt } });
    assert.equal(x.r.status, 401);
    assert.deepEqual(x.corpo, { ok: false, erro: "sessao" });
    assert.equal(x.b.chamou.length, 0);
  }
  const x = await pedir(LIGAR, { deps: { piloto: () => Promise.reject(new Error("auth")) } });
  assert.equal(x.r.status, 502);
  assert.deepEqual(x.corpo, { ok: false, erro: "falhou" });
});

test("quem tem 2FA e só fez o primeiro passo não liga, não religa nem fecha; sem resposta também não", async (t) => {
  registos(t);
  const comResposta = (falta: () => Promise<unknown>) => ({
    rpcDe: (jwt: string) => async (nome: string) => {
      assert.deepEqual([jwt, nome], [JWT_PILOTO, "falta_2fa"]);
      return await falta();
    },
  });
  for (const corpo of [LIGAR, { acao: "religar", chamada: CHAMADA }, { acao: "fechar", chamada: CHAMADA }]) {
    for (const [falta, status, erro] of [
      [async () => true, 401, "sessao"], [async () => null, 401, "sessao"], [() => Promise.reject(new Error("bd")), 502, "falhou"],
    ] as const) {
      const x = await pedir(corpo, { deps: comResposta(falta) });
      assert.equal(x.r.status, status);
      assert.deepEqual(x.corpo, { ok: false, erro });
      assert.equal(x.b.chamou.length, 0);
    }
  }
});

test("o pedido é validado antes de tocar na base de dados", async () => {
  const valor = LIGAR.valores[0];
  const maus: unknown[] = [
    "", "isto não é JSON", "null", "[]", "3", {}, { acao: "outra", chamada: CHAMADA }, { acao: "outra" }, { chamada: CHAMADA },
    ...[undefined, 3, "x", CHAMADA.toUpperCase().replace("0A1", "0B1"), `${CHAMADA} `].flatMap((chamada) => [{ acao: "fechar", chamada }, { acao: "religar", chamada }]),
    ...Object.entries({
      sessao: [undefined, "x", 1], lingua: [undefined, "pt", "fr-FR"], notas: [undefined, null, "x".repeat(12_001), "a\0b"],
      abertura: [undefined, "", "x".repeat(601)], aviso: [undefined, "", "a b", "x".repeat(41), 1],
      participantes: [undefined, null, "pneus", ["pneus", "pneus"], ["pneus", "energia"], ["piloto"], [null], ["performance", "pneus", "estratega", "setup"]],
      valores: [
        undefined, null, {}, [null], [3], [{ ...valor, ref: "Volta 7" }], [{ ...valor, ref: "" }], [{ ...valor, ref: "x".repeat(41) }],
        [{ ...valor, texto: "" }], [{ ...valor, texto: "x".repeat(161) }], [{ ...valor, texto: 7 }], [{ ...valor, especialista: "piloto" }],
        [{ ref: "a", texto: "b" }], [valor, valor], Array.from({ length: 251 }, (_, i) => ({ ...valor, ref: `v${i}` })),
      ],
    }).flatMap(([campo, valores]) => valores.map((v) => ({ ...LIGAR, [campo]: v }))),
  ];
  for (const m of maus) {
    const x = await pedir(m);
    assert.equal(x.r.status, 400, JSON.stringify(m).slice(0, 120));
    assert.deepEqual(x.corpo, { ok: false, erro: "pedido" });
    assert.equal(x.b.chamou.length, 0);
  }
  const x = await pedir({ ...LIGAR, notas: "x".repeat(64 * 1024) });
  assert.equal(x.r.status, 413);
  assert.equal(x.b.chamou.length, 0);
});

test("limites aceites: 250 valores, sem participantes; os campos a mais não passam", async () => {
  const valores = Array.from({ length: 250 }, (_, i) => ({ ref: `v_${i}`, texto: "x", especialista: null, extra: "não passa" }));
  const x = await pedir({ ...LIGAR, valores, participantes: [], notas: "", outro: 1 });
  assert.equal(x.r.status, 200);
  const args = x.b.args("pedir_chamada")[0];
  assert.deepEqual((args.p_valores as unknown[])[249], { ref: "v_249", texto: "x", especialista: null });
  assert.equal(Object.keys(args).length, 8);
  // Uma lista vazia é uma recusa normal da base de dados ("sem_dados"), não um pedido mal feito.
  assert.equal((await pedir({ ...LIGAR, valores: [] })).b.nomes()[0], "pedir_chamada");
});

test("só POST", async () => {
  for (const caminho of ["chamada", "chamada/ronda"]) {
    const b = baseFalsa();
    const r = await handle(new Request(`${BASE}/${caminho}`), deps(b, elevenLabsFalsa()));
    assert.equal(r.status, 405);
    assert.equal(b.chamou.length, 0);
  }
});

// ---- Super Admin -----------------------------------------------------------------------

function admin(corpo: unknown, op: { base?: Base; el?: El } = {}) {
  const b = baseFalsa(op.base);
  Object.assign(b.config, { agentes: {} });
  const el = elevenLabsFalsa(op.el);
  const correr = async (jwt = JWT_ADMIN) => {
    const r = await handle(new Request(`${BASE}/chamada`, { method: "POST", headers: { Authorization: `Bearer ${jwt}` }, body: JSON.stringify(corpo) }), deps(b, el));
    return { status: r.status, corpo: await r.json() as Record<string, unknown> };
  };
  return { b, el, correr };
}
const APLICAR = { acao: "aplicar_agente", lingua: "pt-PT" };

test("Super Admin: sem ele (ou sem o 2FA), nenhuma ação passa", async () => {
  for (const corpo of [{ acao: "estado" }, { acao: "saldo" }, APLICAR, { acao: "ensaio_texto", lingua: "pt-PT", texto: "Olá" }]) {
    for (const [op, jwt] of [[{}, JWT_PILOTO], [{}, ""], [{ is_super_admin: () => false }, JWT_ADMIN], [{ is_super_admin: () => "true" }, JWT_ADMIN]] as const) {
      const x = admin(corpo, { base: op });
      assert.deepEqual(await x.correr(jwt), { status: 403, corpo: { ok: false, erro: "sem_permissao" } });
      assert.deepEqual(x.b.nomes().filter((n) => n !== "is_super_admin"), []);
      assert.equal(x.el.pedidos.length, 0);
    }
  }
});

test("Super Admin: estado e saldo, com o JWT dele e sem segredos na resposta", async () => {
  const e = admin({ acao: "estado" });
  const r = await e.correr();
  assert.equal(r.corpo.ok, true);
  assert.deepEqual(r.corpo.falta, ["treino"]);
  assert.ok(e.b.chamou.every((c) => c.quem === "admin"));
  const s = admin({ acao: "saldo" });
  assert.deepEqual((await s.correr()).corpo, { ok: true, creditos: 20_000, reserva: 6000 });
  assert.equal((await admin({ acao: "outra", lingua: "pt-PT" }).correr()).status, 400);
  assert.equal((await admin({ acao: "aplicar_agente", lingua: "pt" }).correr()).status, 400);
});

test("aplicar_agente: cria o segredo, o aviso e o agente, e guarda cada id em nome do Super Admin", async () => {
  const x = admin(APLICAR);
  const r = await x.correr();
  assert.deepEqual(r, { status: 200, corpo: { ok: true, agente: "agent_sintetico01", criado: true } });
  assert.deepEqual(x.el.linhas(), [
    "POST /v1/convai/secrets", "POST /v1/workspace/webhooks", "PATCH /v1/workspace/webhooks/webhook_sintetico01", "POST /v1/convai/agents/create",
  ]);
  assert.deepEqual(x.b.args("guardar_endereco_chamada"), [{ p_endereco: `${BASE}/chamada` }]);
  const [modelo, webhook] = x.b.args("guardar_segredo_chamada");
  assert.equal(modelo.p_nome, "modelo");
  assert.match(modelo.p_valor as string, /^[A-Za-z0-9_-]{43}$/);
  assert.deepEqual(webhook, { p_nome: "webhook", p_valor: SEGREDO_WEBHOOK });
  assert.deepEqual(x.b.args("definir_chamada_config"), [
    { p: { segredo_modelo_id: "secret_sintetico01" } }, { p: { webhook_id: "webhook_sintetico01" } }, { p: { agentes: { "pt-PT": "agent_sintetico01" } } },
  ]);
  assert.ok(x.b.chamou.filter((c) => /^(guardar_segredo|definir)/.test(c.nome)).every((c) => c.quem === "admin"));
  assert.equal((x.el.pedidos[0].corpo as { value: string }).value, modelo.p_valor);
  assert.deepEqual((x.el.pedidos[1].corpo as { settings: { webhook_url: string } }).settings.webhook_url, `${BASE}/chamada-fim`);
  // O que segue é exatamente a configuração testada campo a campo em chamada-agente.test.ts.
  assert.deepEqual(x.el.pedidos[3].corpo, configAgente({ lingua: "pt-PT", config: x.b.config, base: BASE }));
  // O segredo é gerado ao acaso: de outra vez sai outro.
  const outro = admin(APLICAR);
  await outro.correr();
  assert.notEqual(outro.b.args("guardar_segredo_chamada")[0].p_valor, modelo.p_valor);
});

test("aplicar_agente repetido: não cria um segundo, repõe a configuração inteira no mesmo agente", async () => {
  const x = admin(APLICAR);
  await x.correr();
  x.el.pedidos.length = 0;
  assert.deepEqual((await x.correr()).corpo, { ok: true, agente: "agent_sintetico01", criado: false });
  assert.deepEqual(x.el.linhas(), ["PATCH /v1/workspace/webhooks/webhook_sintetico01", "PATCH /v1/convai/agents/agent_sintetico01"]);
  assert.deepEqual(x.el.pedidos[1].corpo, configAgente({ lingua: "pt-PT", config: x.b.config, base: BASE }));
  assert.equal(x.b.args("guardar_segredo_chamada").length, 2);
});

test("aplicar_agente interrompido em qualquer passo: repetir continua onde parou", async (t) => {
  registos(t);
  const passos = ["POST /v1/convai/secrets", "POST /v1/workspace/webhooks", "PATCH /v1/workspace/webhooks/webhook_sintetico01", "POST /v1/convai/agents/create"];
  for (const passo of passos) {
    const el: NonNullable<El> = { [passo]: { status: 500 } };
    const x = admin(APLICAR, { el });
    assert.deepEqual(await x.correr(), { status: 502, corpo: { ok: false, erro: "falhou" } }, passo);
    delete el[passo];
    assert.equal((await x.correr()).status, 200, passo);
    for (const p of passos) assert.ok(x.el.linhas().filter((l) => l === p).length <= (p === passo || p.startsWith("PATCH") ? 2 : 1), `${passo}: ${p}`);
    assert.equal(x.b.args("guardar_segredo_chamada").filter((a) => a.p_nome === "modelo").length, 1, passo);
    assert.deepEqual(x.b.config.agentes, { "pt-PT": "agent_sintetico01" });
  }
});

test("aplicar_agente: um segredo novo nunca fica com o registo do antigo", async () => {
  const x = admin(APLICAR);
  Object.assign(x.b.config, { segredo_modelo: null, segredo_modelo_id: "secret_antigo_01" });
  await x.correr();
  assert.equal(x.b.config.segredo_modelo_id, "secret_sintetico01");
  const w = admin(APLICAR);
  Object.assign(w.b.config, { segredo_webhook: null, webhook_id: "webhook_antigo_01" });
  await w.correr();
  assert.equal(w.b.config.webhook_id, "webhook_sintetico01");
});

test("aplicar_agente: sem chave, sem vozes ou numa língua por confirmar não cria nada", async () => {
  const casos: [string, Partial<ConfigServidor>][] = [["pt-PT", { chave_elevenlabs: null }], ["pt-PT", { vozes: {} }], ["pt-BR", { vozes: { "pt-BR": VOZES } }]];
  for (const [lingua, mudar] of casos) {
    const x = admin({ acao: "aplicar_agente", lingua });
    Object.assign(x.b.config, mudar);
    assert.deepEqual(await x.correr(), { status: 503, corpo: { ok: false, erro: "desligada" } });
    assert.equal(x.el.pedidos.length, 0);
    assert.ok(!x.b.nomes().some((n) => /^(guardar|definir)/.test(n)));
  }
});

// ---- Ensaio por texto ------------------------------------------------------------------

const ENSAIO = { acao: "ensaio_texto", lingua: "pt-PT", texto: "  Como estiveram os pneus?  " };
const pedaco = (delta: unknown) => `data: ${JSON.stringify({ choices: [{ index: 0, delta, finish_reason: null }] })}\n\n`;
/** A resposta em SSE, cortada em bocados de 7 bytes (a meio de linhas e de letras com acento). */
const sse = (texto: string, status = 200) => () => {
  const bytes = new TextEncoder().encode(texto);
  return Promise.resolve(new Response(new ReadableStream({
    start(c) {
      for (let i = 0; i < bytes.length; i += 7) c.enqueue(bytes.slice(i, i + 7));
      c.close();
    },
  }), { status }));
};

test("ensaio_texto: pergunta a chamada-modelo com a conversa reservada e junta o que se diz", async () => {
  const el = { [`${BASE}/chamada-modelo`]: sse(
    pedaco({ role: "assistant", content: "É pouco para ter a certeza. " }) + "data: isto não é JSON\n\n" + pedaco({}) +
      pedaco({ tool_calls: [{ index: 0, id: "fim-1", type: "function", function: { name: "end_call", arguments: '{"reason":"despedida","message":"Até à próxima."}' } }] }) + "data: [DONE]\n\n",
  ) };
  const x = admin(ENSAIO, { el });
  x.b.config.segredo_modelo = "segredo_sintetico_do_modelo_000000000000000";
  let visto: RequestInit = {};
  const d = deps(x.b, x.el);
  const r = await handle(new Request(`${BASE}/chamada`, { method: "POST", headers: { Authorization: `Bearer ${JWT_ADMIN}` }, body: JSON.stringify(ENSAIO) }),
    { ...d, pedir: ((u: string, i: RequestInit) => (visto = i, d.pedir(u, i))) as typeof fetch });
  const c = await r.json() as Record<string, unknown>;
  assert.equal(r.status, 200);
  assert.equal(c.resposta, "É pouco para ter a certeza. Até à próxima.");
  assert.ok(Number.isInteger(c.ms_primeira) && Number.isInteger(c.ms_total) && (c.ms_primeira as number) <= (c.ms_total as number));
  const h = new Headers(visto.headers);
  assert.equal(h.get("Authorization"), "Bearer segredo_sintetico_do_modelo_000000000000000");
  assert.equal(h.get("x-lapsmate-conversa"), "ensaio");
  assert.equal(h.get("x-lapsmate-lingua"), "pt-PT");
  assert.deepEqual(JSON.parse(visto.body as string).messages, [{ role: "user", content: "Como estiveram os pneus?" }]);
  assert.deepEqual(x.b.nomes(), ["is_super_admin", "config_chamada_servidor"], "não escreve nada");
});

test("ensaio_texto: recusas e falhas", async (t) => {
  registos(t);
  assert.equal((await admin(ENSAIO).correr()).status, 503, "sem o segredo do modelo");
  for (const texto of [undefined, 3, "", "   ", "x".repeat(301)]) assert.equal((await admin({ ...ENSAIO, texto }).correr()).status, 400);
  for (const r of [sse("", 401), sse("data: [DONE]\n\n"), sse("<html>"), sse(pedaco({ content: "x".repeat(70_000) })), cair]) {
    const x = admin(ENSAIO, { el: { [`${BASE}/chamada-modelo`]: r } });
    x.b.config.segredo_modelo = "segredo_sintetico_do_modelo_000000000000000";
    assert.deepEqual(await x.correr(), { status: 502, corpo: { ok: false, erro: "falhou" } });
  }
});

// ---- Ronda -----------------------------------------------------------------------------

const LER = { conversa: CONVERSA, acao: "ler", idade_s: 300, com_falas: true } as const;
async function ronda(porAcertar: ReturnType<typeof baseFalsa>["porAcertar"], op: { base?: Base; el?: El } = {}, req = new Request(`${BASE}/chamada/ronda`, { method: "POST" })) {
  const b = baseFalsa(op.base);
  b.estado = "terminada";
  b.reservado = 600;
  for (const p of porAcertar) b.conversas.set(p.conversa, { liquidada: p.acao === "apagar", segundos: 0, apagada: false });
  b.porAcertar.push(...porAcertar);
  const el = elevenLabsFalsa(op.el);
  const r = await handle(req, deps(b, el));
  assert.equal(r.status, 204);
  assert.equal(await r.text(), "");
  return { b, el };
}
const LEITURA = `GET /v1/convai/conversations/${CONVERSA}`;

test("ronda: uma chamada perdida acerta-se com o que a ElevenLabs diz", async () => {
  const { b } = await ronda([LER]);
  assert.deepEqual(b.args("liquidar_conversa"), [{ p_conversa: CONVERSA, p_segundos: 312, p_custo_usd: 0.416, p_ouvido: null, p_fala: null, p_antes: "O nosso tempo acabou." }]);
  assert.equal(b.estado, "liquidada");
  assert.equal(b.reservado, 0);
  assert.equal(b.gasto, 312);
  const f = await ronda([LER], { el: { [LEITURA]: { corpo: conversaLida({ status: "failed", transcript: [{ role: "agent", message: "Os mé", interrupted: true }, { role: "user", message: "Pronto." }] }, { cost_fiat: null }) } } });
  assert.deepEqual(f.b.args("liquidar_conversa"), [{ p_conversa: CONVERSA, p_segundos: 312, p_custo_usd: null, p_ouvido: "Os mé", p_fala: "Pronto.", p_antes: "Os mé" }]);
});

test("ronda: ainda a correr, ou sem resposta que sirva, fica para a próxima", async (t) => {
  registos(t);
  const respostas: NonNullable<El>[string][] = [
    ...["in-progress", "processing", "initiated"].map((status) => ({ corpo: conversaLida({ status }) })),
    { status: 404 }, { status: 500 }, { status: 401 }, { corpo: "<html>" }, { corpo: { conversation_id: CONVERSA } },
    { corpo: conversaLida({ conversation_id: "conv_sintetica0002" }) }, { corpo: conversaLida({}, { call_duration_secs: 1e9 }) }, cair,
  ];
  for (const r of respostas) {
    const { b } = await ronda([{ ...LER, idade_s: 7200 }], { el: { [LEITURA]: r } });
    assert.deepEqual(b.args("liquidar_conversa"), [], JSON.stringify(r));
    assert.equal(b.estado, "terminada");
  }
});

test("ronda: um bilhete que ninguém usou devolve a reserva ao fim de 30 minutos, não antes", async () => {
  for (const r of [{ status: 404 }, { corpo: conversaLida({ status: "initiated" }, { call_duration_secs: 0 }) }]) {
    const cedo = await ronda([{ ...LER, com_falas: false, idade_s: 1800 }], { el: { [LEITURA]: r } });
    assert.deepEqual(cedo.b.args("liquidar_conversa"), []);
    const { b } = await ronda([{ ...LER, com_falas: false, idade_s: 1801 }], { el: { [LEITURA]: r } });
    assert.deepEqual(b.args("liquidar_conversa"), [{ p_conversa: CONVERSA, p_segundos: 0, p_custo_usd: 0, p_ouvido: null, p_fala: null, p_antes: null }]);
    assert.equal(b.estado, "sem_efeito");
    assert.equal(b.reservado, 0);
  }
  // Está a decorrer: por velho que seja o bilhete, não se dá por morta.
  const { b } = await ronda([{ ...LER, com_falas: false, idade_s: 9999 }], { el: { [LEITURA]: { corpo: conversaLida({ status: "in-progress" }) } } });
  assert.deepEqual(b.args("liquidar_conversa"), []);
});

test("ronda: apaga na ElevenLabs e só marca se ficou mesmo apagada", async (t) => {
  registos(t);
  const APAGAR = { ...LER, acao: "apagar" } as const;
  for (const [status, apagada] of [[204, true], [200, true], [404, true], [500, false], [422, false]] as const) {
    const responde = () => Promise.resolve(new Response(status === 204 ? null : "{}", { status }));
    const { b, el } = await ronda([APAGAR], { el: { [`DELETE /v1/convai/conversations/${CONVERSA}`]: responde } });
    assert.deepEqual(el.linhas(), [`DELETE /v1/convai/conversations/${CONVERSA}`]);
    assert.equal(b.conversas.get(CONVERSA)!.apagada, apagada);
  }
});

test("ronda: uma que falhe não estraga as outras, e os registos não têm ids", async (t) => {
  const escrito = registos(t);
  const outra = "conv_sintetica0002";
  const { b } = await ronda([{ ...LER, conversa: outra }, LER, { ...LER, conversa: "conv_sintetica0003", acao: "apagar" }], {
    el: { [`GET /v1/convai/conversations/${outra}`]: cair, "DELETE /v1/convai/conversations/conv_sintetica0003": { corpo: {} } },
  });
  assert.deepEqual(b.args("liquidar_conversa").map((a) => a.p_conversa), [CONVERSA]);
  assert.deepEqual(b.args("conversa_apagada"), [{ p_conversa: "conv_sintetica0003" }]);
  assert.deepEqual(escrito, ["chamada: por acertar elevenlabs sem resposta"]);
});

test("ronda: é pública e não aproveita nada do pedido", async () => {
  const limpo = await ronda([LER]);
  const req = new Request(`${BASE}/chamada/ronda?conversa=conv_de_outro_0001`, {
    method: "POST", headers: { "X-Piloto": JWT_PILOTO, Authorization: "Bearer x" }, body: JSON.stringify({ conversa: "conv_de_outro_0001", acao: "apagar" }),
  });
  const { b, el } = await ronda([LER], {}, req);
  assert.equal(req.bodyUsed, false);
  assert.deepEqual(b.chamou, limpo.b.chamou);
  assert.deepEqual(el.pedidos, limpo.el.pedidos);
});

test("ronda: responde 204 sem trabalho, sem chave ou com a base em baixo; fechar as perdidas não depende da chave", async (t) => {
  registos(t);
  const nada = await ronda([]);
  assert.deepEqual(nada.b.nomes(), ["chamadas_por_acertar"]);
  assert.equal(nada.el.pedidos.length, 0);
  const semChave = await ronda([LER], { base: { config_chamada_servidor: () => ({ chave_elevenlabs: null }) } });
  assert.equal(semChave.b.nomes()[0], "chamadas_por_acertar");
  assert.equal(semChave.el.pedidos.length, 0);
  await ronda([], { base: { chamadas_por_acertar: falhar("bd") } });
});
