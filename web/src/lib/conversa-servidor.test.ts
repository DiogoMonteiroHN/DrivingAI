// Tudo falso e local: nem Supabase, nem ElevenLabs. Ids, segredos e números inventados.
import assert from "node:assert/strict";
import { test, type TestContext } from "node:test";
import { baseFalsa, BILHETE, CHAMADA, CONVERSA, deps as depsFuncao, elevenLabsFalsa, JWT_PILOTO, PILOTO, TOKEN_SITE, VOZES } from "../../../supabase/functions/chamada/falsos.ts";
import { handle } from "../../../supabase/functions/chamada/handler.ts";
import { ESPECIALISTAS as DO_SERVIDOR, LINGUAS, STATUS_ERRO } from "../../../supabase/functions/_shared/chamada-tipos.ts";
import { montarConversa } from "./chamada-valores.ts";
import {
  type Deps, doProprioSite, lerAberta, lerDisponibilidade, lerEstado, lerPedido, MAX_PEDIDO, responderGet, responderPost,
} from "./conversa-servidor.ts";
import { AVISO_CONVERSA, LINGUAS_CONVERSA, STATUS_CONVERSA } from "./conversa-tipos.ts";
import { dicionario, frases, leiturasMonza, monza } from "./equipa-exemplo.ts";
import { factosEquipa } from "./equipa-factos.ts";
import { ESPECIALISTAS } from "./equipa-sessao.ts";

const SESSAO = "00000000-0000-4000-8000-0000000000b1";
const OUTRA_SESSAO = "00000000-0000-4000-8000-0000000000b2";
const LIGAR = { acao: "ligar", lingua: "pt-PT", aviso: AVISO_CONVERSA };
const ENV = { SUPABASE_URL: "https://projeto.example", SUPABASE_ANON_KEY: "anon-sintetica", SITE_SERVIDOR_TOKEN: TOKEN_SITE };
const DISPONIVEL = { disponivel: true, minutos_restantes: 12, max_s: 600 };
const ABERTA = { ok: true, chamada: CHAMADA, token: BILHETE, conversa: CONVERSA, max_s: 600, participantes: [{ especialista: "pneus", voz_id: VOZES.voz2 }] };

const d = dicionario("pt");
const conversa = montarConversa({
  sessao: monza, mensagens: [], decisoes: [],
  contexto: {
    contexto: "", pista: "Monza", voltas: monza.laps, leituras: leiturasMonza, anteriores: [], programas: "", aChegar: false, plano: null,
    equipa: factosEquipa({ jogo: monza.jogo, tipo_sessao: monza.tipo_sessao, condicoes: monza.condicoes, voltas: monza.laps, frases: frases("pt-PT"), ...leiturasMonza }),
  },
}, { ...d.conta.sessoes.conversaDados, factos: d.conta.sessoes.equipa.factos, compostos: d.conta.estilo.compostos, campos: d.biblioteca.nomesValores, lingua: "pt-PT", sep: "," })!;

type Pedido = { url: string; cabecalhos: Headers; corpo: Record<string, unknown> };
/** Dependências falsas; `funcao` é o que a função `chamada` responde. */
function falsas(mudar: Partial<Deps> = {}, funcao: { status?: number; corpo?: unknown } | (() => Promise<Response>) = { corpo: ABERTA }) {
  const pedidos: Pedido[] = [];
  const preparadas: unknown[][] = [];
  const deps: Deps = {
    piloto: async () => ({ id: PILOTO, jwt: JWT_PILOTO }),
    termos: async () => true,
    estado: async () => ({ data: DISPONIVEL, codigo: null }),
    sessaoDe: async () => ({ data: SESSAO, codigo: null }),
    preparar: async (...a) => (preparadas.push(a), conversa),
    espera: () => 0,
    env: ENV,
    pedir: (async (url: string, init: RequestInit) => {
      pedidos.push({ url, cabecalhos: new Headers(init.headers), corpo: JSON.parse(String(init.body)) });
      if (typeof funcao === "function") return await funcao();
      return new Response(typeof funcao.corpo === "string" ? funcao.corpo : JSON.stringify(funcao.corpo), { status: funcao.status ?? 200 });
    }) as unknown as typeof fetch,
    ...mudar,
  };
  return { deps, pedidos, preparadas };
}
const post = (corpo: unknown, cabecalhos: Record<string, string> = {}) =>
  new Request("https://site.example/x", {
    method: "POST", headers: { "Content-Type": "application/json", ...cabecalhos }, body: typeof corpo === "string" ? corpo : JSON.stringify(corpo),
  });
/** Tudo o que foi para os registos durante o teste. */
function registos(t: TestContext) {
  const linhas: string[] = [];
  t.mock.method(console, "error", (...a: unknown[]) => void linhas.push(a.map(String).join(" ")));
  return linhas;
}

test("os códigos, as línguas e os especialistas são os do contrato do servidor", () => {
  assert.deepEqual(STATUS_CONVERSA, { ...STATUS_ERRO, aviso: 409 });
  assert.deepEqual([...LINGUAS_CONVERSA], [...LINGUAS]);
  assert.deepEqual([...ESPECIALISTAS].sort(), [...DO_SERVIDOR].sort());
  assert.match(AVISO_CONVERSA, /^\d{4}-\d{2}-\d{2}$/);
});

test("origem: só páginas deste site", () => {
  const certa = (o: string | null) => o === null || o === "https://site.example";
  const h = (x: Record<string, string>) => doProprioSite(new Headers(x), certa);
  assert.equal(h({ "sec-fetch-site": "same-origin" }), true);
  for (const s of ["cross-site", "same-site", "none", ""]) assert.equal(h({ "sec-fetch-site": s, origin: "https://site.example" }), false, s);
  assert.equal(h({ origin: "https://site.example" }), true, "um browser sem sec-fetch-site");
  assert.equal(h({ origin: "https://outro.example" }), false);
});

test("pedido: só as três ações, com os campos certos e mais nenhum", () => {
  assert.deepEqual(lerPedido(JSON.stringify(LIGAR)), LIGAR);
  assert.deepEqual(lerPedido(JSON.stringify({ acao: "fechar", chamada: CHAMADA })), { acao: "fechar", chamada: CHAMADA });
  for (const x of [
    null, "", "{", "[]", "null", "7", JSON.stringify({}), JSON.stringify({ ...LIGAR, lingua: "fr-FR" }), JSON.stringify({ ...LIGAR, lingua: "pt" }),
    JSON.stringify({ ...LIGAR, aviso: 1 }), JSON.stringify({ ...LIGAR, aviso: "" }), JSON.stringify({ ...LIGAR, valores: [] }), JSON.stringify({ ...LIGAR, sessao: SESSAO }),
    JSON.stringify({ acao: "religar" }), JSON.stringify({ acao: "religar", chamada: "x" }), JSON.stringify({ acao: "fechar", chamada: CHAMADA, extra: 1 }),
    JSON.stringify({ acao: "fechar", chamada: CHAMADA.toUpperCase() }), JSON.stringify({ acao: "ensaio_texto", lingua: "pt-PT", texto: "x" }),
    '{"acao":"ligar","lingua":"pt-PT","__proto__":{"aviso":"2026-12-24"}}',
  ]) assert.equal(lerPedido(x), null, String(x));
});

test("ligar: o segredo e o JWT vão para a função, os dados saem da sessão e o browser só recebe o bilhete", async () => {
  const x = falsas();
  const r = await responderPost(post(LIGAR), SESSAO, x.deps);
  assert.deepEqual(r, { status: 200, corpo: ABERTA });
  assert.deepEqual(x.preparadas, [[{ id: PILOTO, jwt: JWT_PILOTO }, SESSAO, "pt-PT"]]);
  const [p] = x.pedidos;
  assert.equal(p.url, "https://projeto.example/functions/v1/chamada");
  assert.equal(p.cabecalhos.get("authorization"), `Bearer ${TOKEN_SITE}`);
  assert.equal(p.cabecalhos.get("x-piloto"), JWT_PILOTO);
  assert.deepEqual(p.corpo, { acao: "ligar", sessao: SESSAO, lingua: "pt-PT", aviso: AVISO_CONVERSA, ...conversa });
  assert.doesNotMatch(JSON.stringify(r), new RegExp(`${TOKEN_SITE}|${JWT_PILOTO}`));
});

test("com a função verdadeira do servidor (e a ElevenLabs falsa): ligar, religar e fechar", async () => {
  const b = baseFalsa();
  const el = elevenLabsFalsa();
  const { deps } = falsas({
    pedir: ((url: string, init: RequestInit) => handle(new Request(url, { method: init.method, headers: init.headers, body: init.body }), depsFuncao(b, el))) as typeof fetch,
  });
  const ligou = await responderPost(post(LIGAR), SESSAO, deps);
  assert.deepEqual(ligou, { status: 200, corpo: {
    ok: true, chamada: CHAMADA, token: BILHETE, conversa: CONVERSA, max_s: 600,
    participantes: [{ especialista: "performance", voz_id: VOZES.voz1 }, { especialista: "diretor", voz_id: VOZES.voz3 }, { especialista: "pneus", voz_id: VOZES.voz2 }],
  } });
  const [pedida] = b.args("pedir_chamada");
  assert.deepEqual([pedida.p_valores, pedida.p_notas, pedida.p_abertura], [conversa.valores, conversa.notas, conversa.abertura]);
  assert.equal((await responderPost(post({ acao: "religar", chamada: CHAMADA }), SESSAO, deps)).status, 200);
  assert.deepEqual(await responderPost(post({ acao: "fechar", chamada: CHAMADA }), SESSAO, deps), { status: 200, corpo: { ok: true } });
  assert.deepEqual(b.args("terminar_chamada"), [{ p_user: PILOTO, p_chamada: CHAMADA, p_motivo: "piloto" }]);
});

test("antes de tudo: pedido, tamanho, aviso e sessão do piloto (sem ler dados nem chamar a função)", async () => {
  const casos: [Request, string, Partial<Deps>, number, string][] = [
    [post("x"), SESSAO, {}, 400, "pedido"],
    [post(LIGAR), "abc", {}, 400, "pedido"],
    [post(LIGAR, { "Content-Type": "text/plain" }), SESSAO, {}, 400, "pedido"],
    [post(JSON.stringify(LIGAR) + " ".repeat(MAX_PEDIDO)), SESSAO, {}, 400, "pedido"],
    [post(LIGAR, { "Content-Length": "9999" }), SESSAO, {}, 400, "pedido"],
    [post({ ...LIGAR, aviso: "2026-01-01" }), SESSAO, {}, 409, "aviso"],
    [post(LIGAR), SESSAO, { piloto: async () => "sessao" }, 401, "sessao"],
    [post(LIGAR), SESSAO, { piloto: async () => null }, 503, "desligada"],
    [post(LIGAR), SESSAO, { espera: () => 5 }, 429, "tentativas"],
  ];
  for (const [req, sessao, mudar, status, erro] of casos) {
    const x = falsas(mudar);
    assert.deepEqual(await responderPost(req, sessao, x.deps), { status, corpo: { ok: false, erro } }, erro);
    assert.equal(x.pedidos.length + x.preparadas.length, 0, erro);
  }
});

test("um corpo grande sem dizer o tamanho para de se ler a meio", async () => {
  let lidos = 0;
  const corpo = new ReadableStream<Uint8Array>({ pull(c) { lidos++; c.enqueue(new Uint8Array(1024).fill(32)); } });
  const req = new Request("https://site.example/x", { method: "POST", headers: { "Content-Type": "application/json" }, body: corpo, duplex: "half" } as RequestInit);
  assert.equal((await responderPost(req, SESSAO, falsas().deps)).status, 400);
  assert.ok(lidos <= 5, String(lidos));
});

test("sem dados, sem leitura e sem segredo configurado: nada é pedido à função", async (t) => {
  registos(t);
  for (const [mudar, status, erro] of [
    [{ preparar: async () => null }, 422, "sem_dados"], [{ preparar: async () => "falhou" as const }, 502, "falhou"],
    [{ env: { ...ENV, SITE_SERVIDOR_TOKEN: undefined } }, 503, "desligada"], [{ env: { ...ENV, SITE_SERVIDOR_TOKEN: "curto" } }, 503, "desligada"],
  ] as [Partial<Deps>, number, string][]) {
    const x = falsas(mudar);
    assert.deepEqual(await responderPost(post(LIGAR), SESSAO, x.deps), { status, corpo: { ok: false, erro } });
    assert.equal(x.pedidos.length, 0);
  }
});

test("as recusas da função passam com o código delas; o que é problema nosso é só 'falhou'", async (t) => {
  const escrito = registos(t);
  for (const [erro, status] of Object.entries(STATUS_ERRO)) {
    const nosso = erro === "pedido" || erro === "sem_permissao";
    const r = await responderPost(post(LIGAR), SESSAO, falsas({}, { status, corpo: { ok: false, erro, detalhe: "segredo interno" } }).deps);
    assert.deepEqual(r, nosso ? { status: 502, corpo: { ok: false, erro: "falhou" } } : { status, corpo: { ok: false, erro } }, erro);
  }
  const emCurso = (chamada: unknown) => responderPost(post(LIGAR), SESSAO, falsas({}, { status: 409, corpo: { ok: false, erro: "em_curso", chamada } }).deps);
  assert.deepEqual((await emCurso(CHAMADA)).corpo, { ok: false, erro: "em_curso", chamada: CHAMADA });
  assert.deepEqual((await emCurso("<script>")).corpo, { ok: false, erro: "em_curso" });
  for (const f of [
    { status: 500, corpo: "<html>erro interno" }, { status: 404, corpo: { code: "NOT_FOUND", message: "x" } }, { corpo: { ok: false, erro: "constructor" } },
    { corpo: { ...ABERTA, token: "" } }, { corpo: { ...ABERTA, participantes: [{ especialista: "outro", voz_id: "x" }] } }, { corpo: "null" },
    () => Promise.reject(new TypeError(`sem rede ${TOKEN_SITE} ${JWT_PILOTO}`)),
  ]) assert.deepEqual(await responderPost(post(LIGAR), SESSAO, falsas({}, f).deps), { status: 502, corpo: { ok: false, erro: "falhou" } });
  // Nos registos: só códigos.
  assert.ok(escrito.length > 0);
  assert.doesNotMatch(escrito.join("\n"), new RegExp([TOKEN_SITE, JWT_PILOTO, BILHETE, PILOTO, SESSAO, CHAMADA, "interno", "volta"].join("|")));
});

test("fechar é leve: não prepara nada, passa com os outros limites gastos e uma conversa já fechada também dá ok", async () => {
  const nada = () => assert.fail("não devia ler nada");
  const x = falsas({ espera: (_, que) => (que === "fechar" ? 0 : 99), preparar: nada, termos: nada }, { corpo: { ok: true, outra: "coisa" } });
  const fechar = () => post({ acao: "fechar", chamada: CHAMADA });
  assert.deepEqual(await responderPost(fechar(), SESSAO, x.deps), { status: 200, corpo: { ok: true } });
  assert.deepEqual(x.pedidos[0].corpo, { acao: "fechar", chamada: CHAMADA });
  // Um programa a repetir trava-se antes de chegar à função e à base de dados.
  const y = falsas({ espera: (_, que) => (que === "fechar" ? 1 : 0) });
  assert.deepEqual(await responderPost(fechar(), SESSAO, y.deps), { status: 429, corpo: { ok: false, erro: "tentativas" } });
  assert.equal(y.pedidos.length, 0);
});

test("sem a versão atual dos Termos não se abre nem se continua; ler e fechar sim", async () => {
  const x = falsas({ termos: async () => false, estado: async (c) => ({ data: c ? { estado: "aberta", resta_s: 9, falas: [], decisoes: [] } : DISPONIVEL, codigo: null }) }, { corpo: { ok: true } });
  for (const p of [LIGAR, { acao: "religar", chamada: CHAMADA }]) {
    assert.deepEqual(await responderPost(post(p), SESSAO, x.deps), { status: 401, corpo: { ok: false, erro: "sessao" } });
  }
  assert.equal(x.pedidos.length + x.preparadas.length, 0);
  assert.equal((await responderPost(post({ acao: "fechar", chamada: CHAMADA }), SESSAO, x.deps)).status, 200);
  assert.equal((await responderGet(CHAMADA, SESSAO, "pt-PT", x.deps)).status, 200);
});

test("sem a sessão confirmada (ou com o segundo passo por fazer) nada se lê nem se pede, nem fechar", async () => {
  // Quem confirma é `sessaoCompleta` (segundo-passo.test.ts); aqui, que tudo o resto espera por ela.
  const usadas: string[] = [];
  const nunca = (nome: string) => async () => { usadas.push(nome); throw new Error(nome); };
  const x = falsas({
    piloto: async () => "sessao", termos: nunca("termos"), estado: nunca("estado"), sessaoDe: nunca("sessaoDe"), preparar: nunca("preparar"),
    espera: () => { usadas.push("espera"); return 0; },
  });
  const semSessao = { status: 401, corpo: { ok: false, erro: "sessao" } };
  for (const chamada of [null, CHAMADA]) assert.deepEqual(await responderGet(chamada, SESSAO, "pt-PT", x.deps), semSessao);
  for (const p of [LIGAR, { acao: "religar", chamada: CHAMADA }, { acao: "fechar", chamada: CHAMADA }]) assert.deepEqual(await responderPost(post(p), SESSAO, x.deps), semSessao);
  assert.deepEqual([usadas, x.pedidos], [[], []]);
});

test("GET: se pode falar, e porque não", async (t) => {
  registos(t);
  const pedir = (data: unknown, codigo: string | null = null) => responderGet(null, SESSAO, "pt-PT", falsas({ estado: async () => ({ data, codigo }) }).deps);
  assert.deepEqual(await pedir(DISPONIVEL), { status: 200, corpo: DISPONIVEL });
  assert.deepEqual((await pedir({ disponivel: false, motivo: "em_curso", minutos_restantes: 3, max_s: 0, chamada_por_terminar: CHAMADA, outra: 1 })).corpo,
    { disponivel: false, motivo: "em_curso", minutos_restantes: 3, max_s: 0, chamada_por_terminar: CHAMADA });
  const desligada = { status: 200, corpo: { disponivel: false, motivo: "desligada", minutos_restantes: 0, max_s: 0 } };
  assert.deepEqual(await pedir(null, "PGRST202"), desligada, "antes da migração: desligada, sem erros no ecrã");
  assert.deepEqual(await responderGet(null, SESSAO, "pt-PT", falsas({ piloto: async () => null }).deps), desligada);
  assert.deepEqual(await pedir(null, "57014"), { status: 502, corpo: { ok: false, erro: "falhou" } });
  assert.equal((await pedir({ disponivel: "sim" })).status, 502);
  assert.equal((await responderGet(null, SESSAO, "pt-PT", falsas({ piloto: async () => "sessao" }).deps)).status, 401);
  assert.equal((await responderGet(null, SESSAO, "pt-PT", falsas({ espera: () => 1 }).deps)).status, 429);
});

test("GET ?chamada=: a conversa até aqui; a de outro piloto responde como uma que não existe", async () => {
  const vistas: unknown[] = [];
  const pedir = (chamada: string, data: unknown, codigo: string | null = null) =>
    responderGet(chamada, SESSAO, "en-GB", falsas({ estado: async (...a) => (vistas.push(a), { data, codigo }) }).deps);
  const estado = {
    estado: "aberta", resta_s: 412,
    falas: [{ papel: "piloto", especialista: null, texto: "olá" }, { papel: "engenheiro", especialista: "pneus", texto: "médios" }, { papel: "outro", texto: "x" }],
    decisoes: [{ tipo: "setup", texto: "asa" }, { tipo: "x", texto: "y" }],
  };
  assert.deepEqual((await pedir(CHAMADA, estado)).corpo, { ...estado, falas: estado.falas.slice(0, 2), decisoes: estado.decisoes.slice(0, 1) });
  assert.deepEqual(vistas, [[CHAMADA, "en-GB"]]);
  assert.deepEqual(await pedir(CHAMADA, null), { status: 400, corpo: { ok: false, erro: "pedido" } });
  assert.deepEqual(await pedir("x' or 1=1", estado), { status: 400, corpo: { ok: false, erro: "pedido" } });
  assert.equal(vistas.length, 2, "um id mal feito nem chega à base de dados");
  assert.deepEqual(await pedir(CHAMADA, null, "PGRST202"), { status: 503, corpo: { ok: false, erro: "desligada" } });
});

test("uma conversa de outra sessão não se vê nem se continua aqui, mas pode terminar-se", async (t) => {
  const escrito = registos(t);
  const estado = { estado: "aberta", resta_s: 412, falas: [{ papel: "piloto", especialista: null, texto: "fala de outra sessão" }], decisoes: [] };
  const com = (data: unknown, codigo: string | null = null) => falsas({ estado: async () => ({ data: estado, codigo: null }), sessaoDe: async () => ({ data, codigo }) });
  const religar = () => post({ acao: "religar", chamada: CHAMADA });
  for (const [data, codigo, status, erro] of [
    [OUTRA_SESSAO, null, 400, "pedido"], [null, null, 400, "pedido"], [null, "42P01", 503, "desligada"], [null, "PGRST205", 503, "desligada"], [null, "57014", 502, "falhou"],
  ] as const) {
    const x = com(data, codigo);
    const resposta = { status, corpo: { ok: false, erro } };
    assert.deepEqual(await responderGet(CHAMADA, SESSAO, "pt-PT", x.deps), resposta);
    assert.deepEqual(await responderPost(religar(), SESSAO, x.deps), resposta);
    assert.equal(x.pedidos.length, 0, "religar nem chega à função");
    assert.equal((await responderPost(post({ acao: "fechar", chamada: CHAMADA }), SESSAO, x.deps)).status, 200);
  }
  assert.equal((await responderGet(CHAMADA, SESSAO, "pt-PT", com(SESSAO).deps)).status, 200);
  assert.equal((await responderPost(religar(), SESSAO, com(SESSAO).deps)).status, 200);
  assert.equal((await responderGet(null, "abc", "pt-PT", com(SESSAO).deps)).status, 400);
  assert.doesNotMatch(escrito.join("\n"), new RegExp([CHAMADA, SESSAO, OUTRA_SESSAO, "fala de"].join("|")));
});

test("o que não tem a forma do contrato não passa", () => {
  assert.deepEqual(lerAberta({ ...ABERTA, chave: "x" }), ABERTA, "um campo a mais fica de fora");
  for (const mau of [null, [], { ...ABERTA, ok: false }, { ...ABERTA, chamada: "x" }, { ...ABERTA, max_s: 0 }, { ...ABERTA, max_s: 1.5 }, { ...ABERTA, token: "a b" }, { ...ABERTA, conversa: "../x" }, { ...ABERTA, participantes: null }]) assert.equal(lerAberta(mau), null);
  for (const mau of [null, { ...DISPONIVEL, max_s: -1 }, { ...DISPONIVEL, minutos_restantes: null }, { disponivel: false, motivo: "outro", minutos_restantes: 0, max_s: 0 }]) assert.equal(lerDisponibilidade(mau), null);
  for (const mau of [null, { estado: "x", resta_s: 0, falas: [], decisoes: [] }, { estado: "aberta", resta_s: 0, falas: null, decisoes: [] }]) assert.equal(lerEstado(mau), null);
});
