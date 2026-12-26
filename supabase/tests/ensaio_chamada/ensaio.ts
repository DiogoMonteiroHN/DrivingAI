// Ensaio completo da conversa por voz (docs/CHAMADA.md): as três funções verdadeiras (no Deno), a
// base de dados verdadeira (Postgres local com todas as migrações) e a ElevenLabs e a IA a fingir,
// em 127.0.0.1. Nada sai da máquina nem gasta créditos. Tempos, frases, ids e segredos INVENTADOS.
//
// Corre em scripts/test-supabase.sh. À mão, com PGHOST, PGPORT, PGUSER e PGDATABASE a apontar para
// uma base de dados só para isto, com o stub, as migrações e o 01_sessoes_2fa.sql:
//   node --experimental-strip-types --no-warnings --test supabase/tests/ensaio_chamada/ensaio.ts

import assert from "node:assert/strict";
import { type ChildProcess, spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";
import { ADMIN, ANON, CHAVE_ELEVENLABS, type Conversa, jwtDe, ler, Nuvem, PROJETO, rpc, SAIDA, SERVICO, sql, USO } from "./nuvem.ts";

const TOKEN_SITE = "segredo-sintetico-do-site-000000000000";
const VOZES = { engenheiro: "vozSintetica00", voz1: "vozSintetica01", voz2: "vozSintetica02", voz3: "vozSintetica03" };
const piloto = (n: number) => `00000000-0000-4000-8000-0000000000${String(n).padStart(2, "0")}`;
const sessao = (n: number) => `00000000-0000-4000-8000-0000000001${String(n).padStart(2, "0")}`;

const nuvem = new Nuvem();
let deno: ChildProcess;
let registos = "";

before(async () => {
  await sql(readFileSync(new URL("preparar.sql", import.meta.url), "utf8"));
  const endereco = await nuvem.abrir();
  // Só estas variáveis: nada do ambiente de quem corre chega às funções.
  const { PATH, HOME, DENO_DIR } = process.env;
  deno = spawn("deno", ["run", "--quiet", "--no-check", "--allow-env", "--allow-read", "--allow-net=127.0.0.1", new URL("funcoes.ts", import.meta.url).pathname], {
    env: { PATH, HOME, ...(DENO_DIR ? { DENO_DIR } : {}), ENSAIO_NUVEM: endereco, SUPABASE_URL: PROJETO, SUPABASE_ANON_KEY: ANON, SUPABASE_SERVICE_ROLE_KEY: SERVICO, SITE_SERVIDOR_TOKEN: TOKEN_SITE },
  });
  nuvem.funcoes = await new Promise<string>((pronto, falhou) => {
    const juntar = (b: Buffer) => {
      registos += b;
      const onde = /pronto em (\S+)/.exec(registos);
      if (onde) pronto(onde[1]);
    };
    deno.stdout!.on("data", juntar);
    deno.stderr!.on("data", juntar);
    deno.on("exit", () => falhou(new Error(`as funções não arrancaram: ${registos}`)));
  });
});
after(() => {
  deno?.kill();
  nuvem.fechar();
});

// ---- Atalhos ---------------------------------------------------------------------------

type Ligada = { ok: true; chamada: string; token: string; conversa: string; max_s: number; participantes: unknown[] };

async function chamada(cabecalhos: Record<string, string>, corpo: unknown): Promise<{ status: number; corpo: Record<string, unknown> }> {
  const r = await nuvem.pedir(`${PROJETO}/functions/v1/chamada`, { method: "POST", headers: cabecalhos, body: JSON.stringify(corpo) });
  return { status: r.status, corpo: await r.json() };
}
const site = (n: number, corpo: unknown) => chamada({ Authorization: `Bearer ${TOKEN_SITE}`, "X-Piloto": jwtDe(piloto(n)) }, corpo);
const admin = (corpo: unknown) => chamada({ Authorization: `Bearer ${jwtDe(ADMIN)}` }, corpo);

const pedido = (n: number) => ({
  acao: "ligar", sessao: sessao(n), lingua: "pt-PT", notas: "Pista seca. A temperatura dos travões não ficou gravada.",
  valores: [
    { ref: "volta_7", texto: "volta 7: 1:31,400", especialista: null },
    { ref: "desgaste_medios", texto: "médios: 2,1% por volta", especialista: "pneus" },
    { ref: "paragem", texto: "paragem entre as voltas 6 e 7", especialista: "estratega" },
  ],
  participantes: ["pneus", "estratega"], abertura: "Olá. A tua melhor foi a [[volta_7]]. Começamos pelos pneus?", aviso: "2026-12-24",
});
async function ligar(n: number, corpo: unknown = pedido(n)): Promise<{ r: Ligada; c: Conversa }> {
  const { status, corpo: r } = await site(n, corpo);
  assert.equal(status, 200, JSON.stringify(r));
  return { r: r as Ligada, c: nuvem.conversas.get(r.conversa as string)! };
}

/** O relógio anda: na ElevenLabs, e tudo o que as conversas têm marcado cá fica mais antigo. */
async function passar(tempo: string): Promise<void> {
  const segundos = await ler(`select extract(epoch from interval '${tempo}')`);
  for (const c of nuvem.conversas.values()) c.passar(segundos);
  await sql(`
  update public.debrief_chamadas set criada_em = criada_em - i, prazo = prazo - i, aberta_em = aberta_em - i, fim = fim - i from (select interval '${tempo}') t (i);
  update public.chamada_conversas set criada_em = criada_em - i, primeira_em = primeira_em - i, ultima_em = ultima_em - i, lida_em = lida_em - i from (select interval '${tempo}') t (i);
  update public.chamada_turnos set pedido_em = pedido_em - i, feito_em = feito_em - i from (select interval '${tempo}') t (i)`);
}
/** O pg_cron: a base de dados vê se há trabalho e, só se houver, chama a função. */
async function ronda(): Promise<boolean> {
  if (!(await ler("select public.rever_chamadas()"))) return false;
  const url = await ler("select url from net.pedidos order by id desc limit 1");
  assert.equal(url, `${PROJETO}/functions/v1/chamada/ronda`);
  assert.equal((await nuvem.pedir(url, { method: "POST", body: "{}" })).status, 204);
  return true;
}
const ficha = (id: string) => ler(`select to_jsonb(c) from public.debrief_chamadas c where id = '${id}'`);
const mensagens = (id: string) =>
  ler(`select jsonb_agg(jsonb_build_array(papel, especialista, texto) order by id) from public.debrief_mensagens where chamada_id = '${id}'`);
const uso = (n: number) =>
  ler(`select coalesce((select jsonb_build_array(segundos, eur, tentativas) from public.uso_chamada where user_id = '${piloto(n)}'), '[0, 0, 0]')`);
const total = () => ler("select coalesce((select jsonb_build_array(segundos, eur) from public.uso_chamada_total), '[0, 0]')");

const ABERTURA = ["Olá. ", "A tua melhor foi a volta sete: um minuto e trinta e um vírgula quatrocentos. ", "Começamos pelos pneus? "];
/** O custo em euros: a voz (USD) e `n` respostas da IA, como a migração as conta. */
const custo = (usd: number, n: number) => {
  const entrada = (USO.input_tokens * 2 + USO.cache_creation_input_tokens * 2.5 + USO.cache_read_input_tokens * 0.1) / 1e6;
  return Math.round((usd + n * (entrada + SAIDA * 10 / 1e6)) / 1.0695 * 1e4) / 1e4;
};
/** Uma porta fechada, para a IA parar a meio, e o que a abre. */
const porta = () => Promise.withResolvers<void>();
/** Espera que as respostas desta chamada fiquem guardadas: a função acaba-as mesmo com a ligação fechada. */
async function guardadas(chamada: string): Promise<void> {
  for (let i = 0; i < 250; i++) {
    if (await ler(`select not exists (select 1 from public.chamada_turnos where chamada_id = '${chamada}' and feito_em is null)`)) return;
    await new Promise((ok) => setTimeout(ok, 20));
  }
  throw new Error("a resposta não ficou guardada");
}
/** Nada por acertar nem por apagar: nem cá, nem na ElevenLabs, nem na ronda seguinte. */
async function nadaPorFazer(): Promise<void> {
  await passar("3 minutes");
  await ronda();
  assert.equal(nuvem.conversas.size, 0, "conversas por apagar na ElevenLabs");
  assert.equal(await ler("select count(*) from public.chamada_conversas where estado <> 'liquidada' or apagada_em is null"), 0);
  assert.equal(await ler("select count(*) from public.chamada_turnos"), 0);
  assert.equal(await ler("select count(*) from public.debrief_chamadas where estado not in ('liquidada', 'sem_efeito') or coalesce(valores::text, notas, abertura) is not null"), 0);
  await passar("3 minutes");
  assert.equal(await ronda(), false, "a ronda ainda tem trabalho");
  assert.equal(nuvem.guiao.length, 0, "respostas da IA por usar");
}

// ---- Os ensaios (por ordem: cada um deixa tudo acertado) ----------------------------------

test("Super Admin: configurar tudo, aplicar o agente e só depois se consegue ligar", async () => {
  const definir = async (p: Record<string, unknown>) => (await rpc(ADMIN, "definir_chamada_config", { p })).erro;
  assert.equal((await site(1, pedido(1))).corpo.erro, "desligada");
  assert.equal((await chamada({ Authorization: `Bearer ${jwtDe(piloto(1))}` }, { acao: "estado" })).status, 403);
  assert.equal((await rpc(piloto(1), "definir_chamada_config", { p: { ligada: true } })).erro, "42501");

  assert.equal((await admin({ acao: "aplicar_agente", lingua: "pt-PT" })).status, 503, "sem chave");
  assert.equal((await rpc(ADMIN, "guardar_segredo_chamada", { p_nome: "elevenlabs", p_valor: CHAVE_ELEVENLABS })).erro, undefined);
  assert.equal(await definir({ treino_excluido_em: "2026-12-24T00:00:00Z", vozes: { "pt-PT": VOZES }, teto_minutos_mes: 600, teto_eur_mes: 100 }), undefined);
  assert.equal(await definir({ ligada: true }), "P0001", "ainda falta o agente");
  const { status, corpo } = await admin({ acao: "aplicar_agente", lingua: "pt-PT" });
  assert.deepEqual([status, corpo.ok, corpo.criado], [200, true, true]);
  assert.deepEqual((await admin({ acao: "aplicar_agente", lingua: "pt-PT" })).corpo, { ok: true, agente: corpo.agente, criado: false });
  assert.deepEqual([nuvem.agentes.size, nuvem.segredos.size, nuvem.webhooks.size], [1, 1, 1], "repetir não cria segundos");
  assert.ok([...nuvem.webhooks.values()][0].repete);

  assert.deepEqual((await admin({ acao: "estado" })).corpo.falta, ["ronda"]);
  assert.equal(await ronda(), false);
  assert.equal(await definir({ ligada: true }), undefined);
  assert.deepEqual((await admin({ acao: "saldo" })).corpo, { ok: true, creditos: 100_000, reserva: 6000 });
  assert.equal((await site(1, pedido(1))).corpo.erro, "desligada", "ligada, mas só para o Super Admin");
  assert.equal(await definir({ so_admin: false }), undefined);

  nuvem.guiao.push({ texto: "<Pneus>[[desgaste_medios]]. Sentiste isso?</Pneus>" });
  const e = (await admin({ acao: "ensaio_texto", lingua: "pt-PT", texto: "Como foram os pneus?" })).corpo;
  assert.equal(e.resposta, "<Pneus>Os médios gastam-se dois vírgula um por cento por volta.</Pneus> <Pneus>Sentiste isso?</Pneus>");
  assert.equal(await ler("select count(*) from public.chamada_turnos"), 0, "o ensaio de texto não escreve");
});

test("uma conversa inteira: abertura, seis respostas, um especialista, uma decisão, despedida, aviso final e acerto", async () => {
  const { r, c } = await ligar(1);
  assert.deepEqual([r.max_s, r.participantes], [600, [{ especialista: "pneus", voz_id: VOZES.voz2 }, { especialista: "estratega", voz_id: VOZES.voz3 }]]);
  assert.deepEqual(await uso(1), [600, 1.1, 1], "fica reservada");
  const ia = nuvem.pedidosIA.length;

  assert.deepEqual(await c.falar(), { pedacos: ABERTURA, fim: null });
  assert.equal(nuvem.pedidosIA.length, ia, "a abertura não gasta IA");

  // 1. Responde o especialista (os valores deste ensaio são nomes: entram a meio da frase).
  nuvem.guiao.push({ texto: "Boa, os pneus. <Pneus>Vi o desgaste, [[desgaste_medios]].</Pneus> Notaste isso no fim?" });
  assert.deepEqual((await c.falar("Sim, vamos aos pneus.")).pedacos,
    ["Boa, os pneus. ", "<Pneus>Vi o desgaste, médios: dois vírgula um por cento por volta.</Pneus> ", "Notaste isso no fim? "]);

  // 2. O piloto ainda não tinha acabado: a ElevenLabs larga a primeira resposta e pede outra.
  const larga = porta();
  nuvem.guiao.push({ texto: "Percebo. Diz-me em que voltas foi.", pausa: [16, larga.promise] });
  await c.largar("Sim, perdi aderência", 1);
  nuvem.guiao.push({ texto: "Isso bate certo com o que vimos. Foi mais à frente ou atrás?" });
  assert.equal((await c.falar("Sim, perdi aderência nas últimas voltas.")).pedacos.length, 2);
  larga.resolve();

  // 3. Interrompido a meio da segunda frase; e a IA inventa um número, que cai.
  c.interromper("Isso bate certo com o que vimos. Foi mais à");
  nuvem.guiao.push({ texto: "Não, a tua melhor foi a [[volta_7]]. São três segundos de diferença." });
  assert.deepEqual((await c.falar("À frente. A minha melhor foi 1:28, não foi?")).pedacos,
    ["Não, a tua melhor foi a volta sete: um minuto e trinta e um vírgula quatrocentos. "]);
  const pedida = nuvem.pedidosIA.at(-1);
  assert.deepEqual([pedida.model, pedida.thinking, pedida.stream, "temperature" in pedida], ["claude-sonnet-5-5", { type: "between_tools" }, true, false]);
  assert.deepEqual(pedida.messages.slice(0, -1).map((m: { content: string }) => m.content), [
    "(A conversa começou.)", "Olá. A tua melhor foi a [[volta_7]]. Começamos pelos pneus?", "Sim, vamos aos pneus.",
    "Boa, os pneus. <Pneus>Vi o desgaste, [[desgaste_medios]].</Pneus> Notaste isso no fim?",
    "Sim, perdi aderência nas últimas voltas.", "Isso bate certo com o que vimos.",
  ], "à IA vai só o que o piloto ouviu");
  assert.ok(!/Sintético|ensaio_|@exemplo|00000000-|conv_/.test(JSON.stringify(pedida)), "sem nome, e-mail nem ids");

  // 4. Uma decisão. 5. O outro especialista. 6. A ElevenLabs repete o mesmo pedido.
  nuvem.guiao.push({ texto: "Combinado, fica para o próximo treino.", ferramentas: [["registar_decisao", { tipo: "treino", texto: "Poupar os médios no início da corrida." }]] });
  await c.falar("Para a próxima poupo os médios no início.");
  nuvem.guiao.push({ texto: "<Estratega>Eu via a [[paragem]].</Estratega> Queres simular isso?" });
  assert.equal((await c.falar("E a paragem?")).pedacos[0], "<Estratega>Eu via a paragem entre as voltas seis e sete.</Estratega> ");
  nuvem.guiao.push({ texto: "Então fica para a próxima sessão." });
  const antes = structuredClone(c.mensagens);
  const sexta = await c.falar("Sim, boa ideia.");
  c.mensagens = antes;
  assert.deepEqual(await c.falar("Sim, boa ideia."), sexta, "o mesmo pedido dá a mesma resposta");
  assert.equal(nuvem.pedidosIA.length, ia + 7, "e não volta à IA");
  assert.equal(new Set(nuvem.pedidosIA.slice(ia).map((p) => JSON.stringify([p.system, p.tools]))).size, 1, "o começo do pedido não muda (cache)");

  // O que o piloto vê no ecrã a meio.
  const meio = (await rpc(piloto(1), "estado_chamada", { p_chamada: r.chamada })).dados as { estado: string; falas: unknown[]; decisoes: unknown[] };
  assert.deepEqual([meio.estado, meio.falas.length, meio.decisoes], ["aberta", 16, [{ tipo: "treino", texto: "Poupar os médios no início da corrida." }]]);

  // Despede-se: o servidor é que acaba.
  nuvem.guiao.push({ texto: "Bom trabalho, até à próxima.", ferramentas: [["terminar_conversa", {}]] });
  assert.deepEqual(await c.falar("Obrigado, até amanhã."), { pedacos: ["Bom trabalho, até à próxima. "], fim: { reason: "despedida" } });
  assert.deepEqual((await c.falar("Olá?")).fim, { reason: "fim" }, "depois do fim não se diz mais nada");
  c.mensagens.pop();
  assert.equal((await ficha(r.chamada)).estado, "terminada");
  const conversa = [
    ["engenheiro", null, "Olá. A tua melhor foi a volta 7: 1:31,400. Começamos pelos pneus?"],
    ["piloto", null, "Sim, vamos aos pneus."],
    ["engenheiro", null, "Boa, os pneus."],
    ["engenheiro", "pneus", "Vi o desgaste, médios: 2,1% por volta."],
    ["engenheiro", null, "Notaste isso no fim?"],
    ["piloto", null, "Sim, perdi aderência nas últimas voltas."],
    ["engenheiro", null, "Isso bate certo com o que vimos."],
    ["piloto", null, "À frente. A minha melhor foi 1:28, não foi?"],
    ["engenheiro", null, "Não, a tua melhor foi a volta 7: 1:31,400."],
    ["piloto", null, "Para a próxima poupo os médios no início."],
    ["engenheiro", null, "Combinado, fica para o próximo treino."],
    ["piloto", null, "E a paragem?"],
    ["engenheiro", "estratega", "Eu via a paragem entre as voltas 6 e 7."],
    ["engenheiro", null, "Queres simular isso?"],
    ["piloto", null, "Sim, boa ideia."],
    ["engenheiro", null, "Então fica para a próxima sessão."],
    ["piloto", null, "Obrigado, até amanhã."],
    ["engenheiro", null, "Bom trabalho, até à próxima."],
  ];
  assert.deepEqual(await mensagens(r.chamada), conversa, "a conversa já está no debrief, sem esperar pelo aviso");
  assert.deepEqual(await ler(`select jsonb_agg(jsonb_build_array(tipo, texto)) from public.debrief_decisoes where session_id = '${sessao(1)}'`),
    [["treino", "Poupar os médios no início da corrida."]]);
  assert.deepEqual(await uso(1), [600, 1.1, 1], "a reserva fica até ao acerto");

  // O aviso final, duas vezes.
  c.acabar(187, 0.2493);
  assert.deepEqual([await c.avisar(), await c.avisar()], [200, 200]);
  const f = await ficha(r.chamada);
  assert.deepEqual([f.estado, f.motivo_fim, f.segundos, f.custo_eur, f.estimado, f.respostas], ["liquidada", "despedida", 187, custo(0.2493, 8), false, 8]);
  assert.deepEqual(await uso(1), [187, f.custo_eur, 1]);
  assert.deepEqual(await total(), [187, f.custo_eur]);
  assert.deepEqual(await mensagens(r.chamada), conversa);
  await nadaPorFazer();
});

test("cancelar antes de o engenheiro falar: a reserva volta quando a ElevenLabs confirma, e nunca antes", async () => {
  const antes = await total();
  const { r } = await ligar(2);
  assert.deepEqual((await site(2, { acao: "fechar", chamada: r.chamada })).corpo, { ok: true });
  assert.deepEqual((await site(2, { acao: "fechar", chamada: r.chamada })).corpo, { ok: true }, "repetível");
  assert.equal((await ficha(r.chamada)).estado, "terminada");
  await passar("5 minutes");
  await ronda();
  assert.deepEqual(await uso(2), [600, 1.1, 1], "o bilhete ainda podia ser usado");
  await passar("26 minutes");
  await ronda();
  assert.deepEqual([(await ficha(r.chamada)).estado, await uso(2), await total()], ["sem_efeito", [0, 0, 1], antes], "conta só como tentativa");
  assert.equal(await mensagens(r.chamada), null);
  await nadaPorFazer();
});

test("falha antes do bilhete: não há conversa nem reserva", async () => {
  const antes = await total();
  nuvem.avariada = true;
  const avariada = await site(3, pedido(3));
  nuvem.avariada = false;
  nuvem.creditos = 6000;
  const semCreditos = await site(3, pedido(3));
  nuvem.creditos = 100_000;
  assert.deepEqual([avariada, semCreditos], [{ status: 502, corpo: { ok: false, erro: "falhou" } }, { status: 503, corpo: { ok: false, erro: "sem_creditos" } }]);
  assert.deepEqual([await uso(3), await total()], [[0, 0, 2], antes]);
  await nadaPorFazer();
});

test("IA em baixo: pede para repetir; à segunda despede-se, termina e acerta", async () => {
  const { r, c } = await ligar(4);
  await c.falar();
  nuvem.guiao.push({ erro: 529 }, { erro: 529 });
  assert.deepEqual(await c.falar("E os pneus?"), { pedacos: ["Perdi a ligação aos dados, repete. "], fim: null });
  assert.deepEqual(await c.falar("E os pneus?"),
    { pedacos: [], fim: { reason: "falhas", message: "Fiquei sem ligação aos dados. Ficamos por aqui, e podes continuar por escrito no debrief." } });
  c.acabar(41, 0.0547);
  assert.equal(await c.avisar(), 200);
  const f = await ficha(r.chamada);
  assert.deepEqual([f.estado, f.motivo_fim, f.segundos, f.custo_eur], ["liquidada", "falhas", 41, custo(0.0547, 0)]);
  assert.equal((await mensagens(r.chamada)).length, 5);
  await nadaPorFazer();
});

test("o aviso final nunca chega: a ronda pergunta à ElevenLabs e acerta, com o que o piloto ouviu", async () => {
  const { r, c } = await ligar(5);
  // O piloto fala antes do engenheiro: ouve a abertura na mesma, sem gastar IA.
  assert.deepEqual(await c.falar("Olá, estás-me a ouvir?"), { pedacos: ABERTURA, fim: null });
  nuvem.guiao.push({ texto: "Fica combinado. Até à próxima.", ferramentas: [["terminar_conversa", {}]] });
  await c.falar("Por hoje chega.");
  assert.equal(await ronda(), true);
  assert.equal((await ficha(r.chamada)).estado, "terminada", "a ElevenLabs ainda não a deu por acabada");
  c.interromper("Fica combinado. Até");
  c.acabar(33, 0.044);
  await passar("3 minutes");
  await ronda();
  const f = await ficha(r.chamada);
  assert.deepEqual([f.estado, f.segundos, f.custo_eur, f.estimado], ["liquidada", 33, custo(0.044, 1), false]);
  assert.deepEqual((await mensagens(r.chamada)).at(-1), ["engenheiro", null, "Fica combinado."]);
  await nadaPorFazer();
});

test("o piloto desliga antes de lhe responderem: a última fala fica no debrief, uma só vez", async () => {
  const { r, c } = await ligar(5);
  await c.falar();
  // Com a resposta a meio: guarda-se logo no fecho. A transcrição traz a mesma fala, que não se repete.
  const p = porta();
  nuvem.guiao.push({ texto: "Bom jantar.", pausa: [0, p.promise] });
  await c.largar("Pronto, vou jantar.", 0);
  assert.deepEqual((await site(5, { acao: "fechar", chamada: r.chamada })).corpo, { ok: true });
  const falas = [["engenheiro", null, "Olá. A tua melhor foi a volta 7: 1:31,400. Começamos pelos pneus?"], ["piloto", null, "Pronto, vou jantar."]];
  assert.deepEqual(await mensagens(r.chamada), falas);
  p.resolve();
  await guardadas(r.chamada);
  c.desligar("Pronto,  vou jantar");
  c.acabar(20, 0.0267);
  assert.equal(await c.avisar(), 200);
  assert.equal((await ficha(r.chamada)).estado, "liquidada");
  assert.deepEqual(await mensagens(r.chamada), falas);
  await nadaPorFazer();

  // Sem ter havido pedido (interrompeu e desligou): só a transcrição a tem, aqui lida pela ronda.
  const { r: r2, c: c2 } = await ligar(5);
  await c2.falar();
  c2.interromper("Olá. A tua");
  c2.desligar("Agora");
  c2.desligar("não posso.");
  assert.deepEqual((await site(5, { acao: "fechar", chamada: r2.chamada })).corpo, { ok: true });
  assert.equal((await mensagens(r2.chamada)).length, 1);
  c2.acabar(8, 0.0107);
  await passar("3 minutes");
  await ronda();
  assert.deepEqual(await mensagens(r2.chamada), [["engenheiro", null, "Olá."], ["piloto", null, "Agora não posso."]]);
  await nadaPorFazer();
});

test("o piloto desliga com a resposta a chegar, e a transcrição traz essa vazia: o que ele ouviu antes fica", async () => {
  const { r, c } = await ligar(4);
  await c.falar();
  nuvem.guiao.push({ texto: "Os travões aguentaram bem." });
  await c.falar("E os travões?");
  const p = porta();
  nuvem.guiao.push({ texto: "Bom jantar.", pausa: [0, p.promise] });
  await c.largar("Pronto, vou jantar.", 0);
  assert.deepEqual((await site(4, { acao: "fechar", chamada: r.chamada })).corpo, { ok: true });
  p.resolve();
  await guardadas(r.chamada);
  const falas = await mensagens(r.chamada);
  assert.deepEqual(falas.slice(1), [["piloto", null, "E os travões?"], ["engenheiro", null, "Os travões aguentaram bem."], ["piloto", null, "Pronto, vou jantar."]]);
  c.desligar("Pronto, vou jantar.");
  c.semResposta();
  c.acabar(25, 0.0333);
  assert.equal(await c.avisar(), 200);
  assert.equal((await ficha(r.chamada)).estado, "liquidada");
  assert.deepEqual(await mensagens(r.chamada), falas);
  await nadaPorFazer();
});

test("o piloto termina com a resposta a meio: fica o que ele ouviu dela, e a decisão, chegue primeiro o aviso ou a resposta", async () => {
  await passar("61 minutes");  // só se liga 10 vezes por hora, entre todos
  for (const primeiro of ["resposta", "aviso"]) {
    const { r, c } = await ligar(10);
    await c.falar();
    const p = porta();
    nuvem.guiao.push({
      texto: "Fica combinado. Travamos mais tarde na primeira curva.", pausa: [16, p.promise],
      ferramentas: [["registar_decisao", { tipo: "treino", texto: "Travar mais tarde na primeira curva." }]],
    });
    await c.largar("Travo mais tarde, então?", 1);
    assert.deepEqual((await site(10, { acao: "fechar", chamada: r.chamada })).corpo, { ok: true });
    const ate = [["engenheiro", null, "Olá. A tua melhor foi a volta 7: 1:31,400. Começamos pelos pneus?"], ["piloto", null, "Travo mais tarde, então?"]];
    assert.deepEqual(await mensagens(r.chamada), ate, "ainda não se sabe o que ele ouviu");
    c.mensagens.push({ role: "user", content: "Travo mais tarde, então?" }, { role: "assistant", content: "" });
    c.interromper("Fica combinado. Trava");
    c.acabar(14, 0.0187);
    if (primeiro === "resposta") {
      p.resolve();
      await guardadas(r.chamada);
      assert.equal(await c.avisar(), 200);
    } else {
      assert.equal(await c.avisar(), 200);
      assert.equal((await ficha(r.chamada)).estado, "terminada", "espera pela resposta");
      p.resolve();
      await guardadas(r.chamada);
      await passar("3 minutes");
      await ronda();
    }
    assert.deepEqual([(await ficha(r.chamada)).estado, (await ficha(r.chamada)).custo_eur], ["liquidada", custo(0.0187, 1)], primeiro);
    assert.deepEqual(await mensagens(r.chamada), [...ate, ["engenheiro", null, "Fica combinado."]], primeiro);
    assert.deepEqual(await ler(`select jsonb_agg(texto) from public.debrief_decisoes where session_id = '${sessao(10)}'`), ["Travar mais tarde na primeira curva."]);
    await sql(`delete from public.debrief_decisoes where session_id = '${sessao(10)}'`);
    await nadaPorFazer();
  }
});

test("o debrief fica com o que o piloto disse e ouviu, mesmo quando fala por cima do engenheiro", async () => {
  const abertura = ["engenheiro", null, "Olá. A tua melhor foi a volta 7: 1:31,400. Começamos pelos pneus?"];
  const fechar = async (n: number, chamada: string, c: Conversa) => {
    assert.deepEqual((await site(n, { acao: "fechar", chamada })).corpo, { ok: true });
    c.acabar(10, 0.0133);
    assert.equal(await c.avisar(), 200);
    assert.equal((await ficha(chamada)).estado, "liquidada");
    await nadaPorFazer();
    return await mensagens(chamada);
  };

  // Interrompe a abertura antes de uma frase inteira, diz uma coisa e termina: é a única fala dele.
  const { r, c } = await ligar(1);
  await c.falar();
  c.interromper("O");
  c.desligar("Afinal agora não posso.");
  assert.deepEqual(await fechar(1, r.chamada, c), [["piloto", null, "Afinal agora não posso."]]);

  // Abre e desliga logo: a transcrição vem sem nada, e a abertura que ele não ouviu sai do debrief.
  await passar("61 minutes");
  const { r: r0, c: c0 } = await ligar(11);
  await c0.falar();
  c0.naoOuvir();
  assert.equal(await fechar(11, r0.chamada, c0), null);

  // Calado, e desliga antes de ouvir a última: a transcrição acaba na anterior.
  const { r: r4, c: c4 } = await ligar(11);
  await c4.falar();
  await passar("35 seconds");
  assert.equal((await c4.falar()).pedacos.length > 0, true);
  c4.naoOuvir();
  assert.deepEqual(await fechar(11, r4.chamada, c4), [abertura]);

  // Duas respostas que começam igual, e a segunda não chegou a sair.
  const { r: r2, c: c2 } = await ligar(1);
  await c2.falar();
  nuvem.guiao.push({ texto: "Certo. Os travões aguentaram bem." }, { texto: "Certo. Na outra curva travaste tarde." });
  await c2.falar("E os travões?");
  c2.interromper("Certo.");
  await c2.falar("E a outra curva?");
  c2.naoOuvir();
  c2.desligar("E o motor?");
  assert.deepEqual(await fechar(1, r2.chamada, c2),
    [abertura, ["piloto", null, "E os travões?"], ["engenheiro", null, "Certo."], ["piloto", null, "E a outra curva? E o motor?"]]);

  // Pede outra coisa com a resposta ainda a ser feita, e a ligação dessa não se fecha: fica o que ouviu dela, e nada mais.
  const { r: r3, c: c3 } = await ligar(9);
  await c3.falar();
  const p = porta();
  const antes = nuvem.pedidosIA.length;
  nuvem.guiao.push({ texto: "Os travões aguentaram bem. Mas a asa podia ter menos carga.", pausa: [40, p.promise] }, { texto: "Diz." });
  const lenta = c3.perguntar("E os travões?");
  while (nuvem.pedidosIA.length === antes) await new Promise((ok) => setTimeout(ok, 5));
  c3.desligar("E os travões?");
  c3.mensagens.push({ role: "assistant", content: "Os trav" });
  await c3.falar("Espera.");
  p.resolve();
  await (await lenta).text();
  assert.deepEqual(await fechar(9, r3.chamada, c3),
    [abertura, ["piloto", null, "E os travões?"], ["piloto", null, "Espera."], ["engenheiro", null, "Diz."]]);
});

test("a ElevenLabs corrige a fala a meio e diz a primeira resposta: é essa que fica, para a IA e no debrief", async () => {
  await passar("61 minutes");
  const abertura = ["engenheiro", null, "Olá. A tua melhor foi a volta 7: 1:31,400. Começamos pelos pneus?"];
  const nota = (texto: string): [string, Record<string, unknown>][] => [["registar_decisao", { tipo: "nota", texto }]];
  for (const ultima of [false, true]) {
    const { r, c } = await ligar(9);
    await c.falar();
    const p = porta();
    nuvem.guiao.push(
      { texto: "Os médios aguentaram bem. Notaste isso?", pausa: [27, p.promise], ferramentas: nota("Poupar os médios.") },
      { texto: "Vou já ver.", ferramentas: nota("Rever a asa.") },
    );
    const { dita, calada } = await c.corrigir("Os remédios aguentaram?", "Os médios aguentaram?", p.resolve);
    assert.deepEqual([dita.pedacos, calada.pedacos], [["Os médios aguentaram bem. ", "Notaste isso? "], ["Vou já ver. "]]);
    if (!ultima) {
      nuvem.guiao.push({ texto: "Então passamos aos travões." });
      await c.falar("Certo.");
      assert.deepEqual(nuvem.pedidosIA.at(-1).messages.slice(2, 4).map((m: { content: string }) => m.content),
        ["Os médios aguentaram?", "Os médios aguentaram bem. Notaste isso?"], "a fala corrigida e a resposta que ele ouviu");
    }
    assert.deepEqual((await site(9, { acao: "fechar", chamada: r.chamada })).corpo, { ok: true });
    c.acabar(20, 0.0266);
    assert.equal(await c.avisar(), 200);
    assert.deepEqual(await mensagens(r.chamada), [
      abertura, ["piloto", null, "Os médios aguentaram?"], ["engenheiro", null, "Os médios aguentaram bem. Notaste isso?"],
      ...(ultima ? [] : [["piloto", null, "Certo."], ["engenheiro", null, "Então passamos aos travões."]]),
    ]);
    assert.deepEqual(await ler(`select jsonb_agg(texto) from public.debrief_decisoes where session_id = '${sessao(9)}'`), ["Poupar os médios."]);
    await sql(`delete from public.debrief_decisoes where session_id = '${sessao(9)}'`);
    await nadaPorFazer();
  }
});

test("nem o aviso nem a ronda têm resposta em 24 h: ao piloto conta o tempo falado, ao total a reserva", async () => {
  const antes = await total();
  const { r, c } = await ligar(6);
  await c.falar();
  await passar("20 seconds");
  nuvem.guiao.push({ texto: "Até à próxima.", ferramentas: [["terminar_conversa", {}]] });
  await c.falar("Até amanhã.");
  nuvem.avariada = true;
  await passar("23 hours");
  await ronda();
  assert.equal((await ficha(r.chamada)).estado, "terminada");
  await passar("61 minutes");
  await ronda();
  const f = await ficha(r.chamada);
  assert.deepEqual([f.estado, f.estimado], ["liquidada", true]);
  assert.ok(f.segundos >= 20 && f.segundos <= 30, `${f.segundos} s`);
  assert.deepEqual([await uso(6), (await total())[0]], [[f.segundos, f.custo_eur, 1], antes[0] + 600]);
  nuvem.avariada = false;
  await nadaPorFazer();
});

test("caiu e o piloto volta: a mesma conversa, com o tempo que resta, e a conta é uma só", async () => {
  const { r, c } = await ligar(7);
  await c.falar();
  nuvem.guiao.push({ texto: "Os médios sofreram mais. Sentiste isso?" });
  await c.falar("Vamos aos pneus.");
  await passar("100 seconds");
  const outra = await site(7, pedido(7));
  assert.deepEqual([outra.status, outra.corpo], [409, { ok: false, erro: "em_curso", chamada: r.chamada }]);

  const { r: r2, c: c2 } = await ligar(7, { acao: "religar", chamada: r.chamada });
  assert.equal(r2.chamada, r.chamada);
  assert.ok(r2.max_s > 480 && r2.max_s <= 500, `${r2.max_s} s`);
  assert.deepEqual((await c.falar("Estás aí?")).fim, { reason: "fim" }, "a conversa antiga já não responde");
  c.mensagens.pop();
  assert.deepEqual((await c2.falar()).pedacos, ["Estou de volta. Continuamos onde ficámos? "]);
  nuvem.guiao.push({ texto: "Então pouparias os médios?" });
  await c2.falar("Sim, senti.");
  assert.deepEqual(nuvem.pedidosIA.at(-1).messages.slice(2, 6).map((m: { content: string }) => m.content),
    ["Vamos aos pneus.", "Os médios sofreram mais. Sentiste isso?", "(A conversa foi retomada.)", "Estou de volta. Continuamos onde ficámos?"], "lembra-se da conversa");

  // O aviso da primeira chega a meio da segunda; o piloto carrega em "Terminar conversa".
  c.acabar(95, 0.127);
  assert.equal(await c.avisar(), 200);
  assert.equal((await ficha(r.chamada)).estado, "aberta");
  assert.deepEqual((await site(7, { acao: "fechar", chamada: r.chamada })).corpo, { ok: true });
  c2.acabar(40, 0.0533);
  assert.equal(await c2.avisar(), 200);
  const f = await ficha(r.chamada);
  assert.deepEqual([f.estado, f.motivo_fim, f.segundos, f.custo_eur], ["liquidada", "piloto", 135, custo(0.1803, 2)]);
  assert.equal((await mensagens(r.chamada)).length, 6);
  assert.deepEqual(await uso(7), [135, f.custo_eur, 1]);
  assert.equal((await site(7, { acao: "religar", chamada: r.chamada })).status, 409);
  await nadaPorFazer();
});

test("último minuto e fim do prazo: avisa uma vez, despede-se e desliga", async () => {
  const { r, c } = await ligar(8);
  await c.falar();
  for (let i = 0; i < 5; i++) {
    await passar("109 seconds");
    if (i === 4) break;
    nuvem.guiao.push({ texto: "Percebo." });
    await c.falar(`Falo da parte ${"seguinte ".repeat(i)}da corrida.`);
  }
  nuvem.guiao.push({ texto: "Diz-me como foi." }, { texto: "Percebido." });
  assert.deepEqual((await c.falar("Posso falar da largada?")).pedacos, ["Diz-me como foi. ", "Falta cerca de um minuto para acabarmos. "]);
  assert.deepEqual((await c.falar("Correu bem.")).pedacos, ["Percebido. "]);
  await passar("60 seconds");
  assert.deepEqual((await c.falar("E mais uma coisa.")).fim, { reason: "prazo", message: "O nosso tempo acabou. As decisões ficam no debrief." });
  c.acabar(603, 0.804);
  assert.equal(await c.avisar(), 200);
  assert.deepEqual([(await ficha(r.chamada)).estado, (await uso(8))[0]], ["liquidada", 603]);
  await nadaPorFazer();
});

test("a ligação cai a meio de uma resposta: repetida, vem inteira e sem outra pergunta à IA; largada, os tokens contam", async () => {
  const { r, c } = await ligar(9);
  await c.falar();
  const ia = nuvem.pedidosIA.length;
  for (const [fala, frases] of [["E os pneus?", 0], ["E a frente?", 1]] as const) {
    const p = porta();
    nuvem.guiao.push({ texto: "Percebo. <Pneus>Vi o desgaste, [[desgaste_medios]].</Pneus> Notaste isso no fim?", pausa: [frases ? 16 : 0, p.promise] });
    await c.largar(fala, frases);
    p.resolve();
    assert.deepEqual(await c.falar(fala), {
      pedacos: ["Percebo. ", "<Pneus>Vi o desgaste, médios: dois vírgula um por cento por volta.</Pneus> ", "Notaste isso no fim? "], fim: null,
    }, `cortada depois de ${frases} frases`);
  }
  // Largada antes da primeira frase, e o piloto continua a falar: não se diz, mas paga-se.
  const p = porta();
  nuvem.guiao.push({ texto: "Não chega a ser dita.", pausa: [0, p.promise] }, { texto: "Percebido." });
  await c.largar("Notei, na travagem", 0);
  assert.deepEqual((await c.falar("Notei, na travagem da primeira curva.")).pedacos, ["Percebido. "]);
  p.resolve();
  nuvem.guiao.push({ texto: "Até à próxima.", ferramentas: [["terminar_conversa", {}]] });
  assert.equal((await c.falar("Obrigado, adeus.")).fim?.reason, "despedida");
  assert.equal(nuvem.pedidosIA.length, ia + 5);
  const f = async () => await ficha(r.chamada);
  for (let i = 0; i < 100 && (await f()).tokens.saida < 5 * SAIDA; i++) await new Promise((ok) => setTimeout(ok, 20));
  assert.deepEqual((await f()).tokens, { entrada: 5 * USO.input_tokens, escrita: 5 * USO.cache_creation_input_tokens, leitura: 5 * USO.cache_read_input_tokens, saida: 5 * SAIDA });
  c.acabar(61, 0.0813);
  assert.equal(await c.avisar(), 200);
  assert.deepEqual([(await f()).estado, (await f()).custo_eur], ["liquidada", custo(0.0813, 5)]);
  assert.equal((await mensagens(r.chamada)).filter((m: string[]) => m[2] === "Notaste isso no fim?").length, 2, "no debrief, a resposta inteira");
  assert.ok(!JSON.stringify(await mensagens(r.chamada)).includes("Não chega"));
  await nadaPorFazer();
});

test("o piloto cala-se: quem se despede é o nosso engenheiro, antes de a ElevenLabs cortar", async () => {
  const { r, c } = await ligar(3);
  await c.falar();
  nuvem.guiao.push({ texto: "Percebo. Em que curva foi?" });
  await c.falar("Foi uma corrida dura.");
  const fins = [];
  for (let i = 0; i < 3; i++) {
    await passar("35 seconds");
    fins.push((await c.falar()).fim);
  }
  assert.deepEqual(fins.map((f) => f?.reason), [undefined, undefined, "silencio"]);
  assert.ok(fins[2]!.message);
  c.acabar(118, 0.157);
  assert.equal(await c.avisar(), 200);
  assert.equal((await ficha(r.chamada)).motivo_fim, "silencio");
  await nadaPorFazer();
});

test("conta apagada com uma conversa por acertar: a transcrição apaga-se na ElevenLabs, e a reserva fica no total", async () => {
  const [antes] = await total();
  const { c } = await ligar(2);
  await c.falar();
  await sql(`delete from auth.users where id = '${piloto(2)}'`);
  assert.deepEqual((await c.falar("Olá?")).fim, { reason: "fim" });
  c.acabar(20, 0.0267);
  assert.equal(await c.avisar(), 200);
  await passar("31 minutes");
  await ronda();
  assert.equal(nuvem.conversas.size, 0);
  assert.equal(await ler("select count(*) from public.chamada_conversas where chamada_id is null"), 0, "nem o id fica");
  assert.equal((await total())[0], antes + 600);
  await nadaPorFazer();
});

test("os registos das funções não levam falas, valores, ids nem segredos", () => {
  assert.match(registos, /chamada-modelo: \d+ ms até à primeira frase/);
  const segredos = [...nuvem.segredos.values(), ...[...nuvem.webhooks.values()].map((w) => w.segredo), CHAVE_ELEVENLABS, SERVICO, TOKEN_SITE];
  for (const s of [...segredos, "conv_", "agent_", "00000000-", "jwt.", "bilhete", "pneus", "vimos", "1:31"]) assert.ok(!registos.includes(s), `nos registos: ${s}`);
});
