import assert from "node:assert/strict";
import { test } from "node:test";
import {
  agruparVozes, erroDaBase, erroDaFuncao, falasDoEnsaio, lerEstado, lerLimite, lerLimites, lerLinguas, lerPergunta, lerQuando,
  lerSegredo, lerVozes, LIMITES, mostrarLimite, NOMES_LIMITE, numeroDoPasso, oQueFalta, paraCampo, passoAberto, percentagem,
} from "./conversa-admin.ts";

// Tudo sintético: ids, chaves e valores inventados.
const VOZES = { engenheiro: "vozSintetica0", voz1: "vozSintetica1", voz2: "vozSintetica2", voz3: "vozSintetica3" };
const bruto = (config: object = {}, resto: object = {}) => ({
  config: {
    ligada: false, so_admin: true, linguas: ["pt-PT"], minutos_piloto_mes: 30, minutos_beta_mes: 10, max_segundos: 600, max_respostas: 30,
    teto_minutos_mes: 15, teto_eur_mes: 25, teto_eur_piloto: 4, creditos_reserva: 6000, treino_excluido_em: null, agentes: {}, vozes: {},
    segredos_em: {}, segredo_modelo_id: null, ...config,
  },
  segredos: { elevenlabs: false, modelo: false, webhook: false },
  falta: ["treino", "segredos", "agentes", "vozes", "ronda"],
  mes: { segundos: 90, eur: 0.4, chamadas: 2, pct: 10 },
  ...resto,
});
const estado = (config: object = {}, resto: object = {}) => {
  const e = lerEstado(bruto(config, resto));
  assert.ok(e);
  return e;
};

test("limites: aceita a vírgula, recusa o que a base de dados recusava", () => {
  assert.equal(lerLimite("teto_eur_mes", " 25,50 "), 25.5);
  assert.equal(lerLimite("teto_eur_mes", "0"), 0);
  assert.equal(lerLimite("max_segundos", "10"), 600);
  assert.equal(lerLimite("max_segundos", "2.5"), 150);
  assert.equal(lerLimite("max_respostas", "60"), 60);
  for (const [nome, mau] of [
    ["max_segundos", "0,5"], ["max_segundos", "10,01"], ["max_respostas", "0"], ["max_respostas", "61"], ["max_respostas", "2,5"],
    ["minutos_piloto_mes", "601"], ["minutos_piloto_mes", "-1"], ["teto_eur_mes", "1e3"], ["teto_eur_mes", "10001"], ["teto_eur_mes", "1,234"],
    ["creditos_reserva", ""], ["creditos_reserva", "10000001"],
  ] as const) assert.equal(lerLimite(nome, mau), null, `${nome}=${mau}`);
  assert.equal(lerLimite("teto_eur_mes", null), null);
  // O que se mostra volta a dar o que estava guardado.
  for (const nome of NOMES_LIMITE) {
    const guardado = LIMITES[nome].max * LIMITES[nome].fator;
    assert.equal(lerLimite(nome, String(mostrarLimite(nome, guardado))), guardado, nome);
  }
  assert.equal(mostrarLimite("max_segundos", 100), 1.67);
  assert.equal(lerLimite("max_segundos", "1.67"), 100);
});

test("limites: diz qual é o primeiro que não serve", () => {
  const bons: Record<string, string> = {
    max_segundos: "10", max_respostas: "30", minutos_piloto_mes: "30", minutos_beta_mes: "10", teto_eur_piloto: "4", teto_minutos_mes: "15",
    teto_eur_mes: "25", creditos_reserva: "6000",
  };
  const r = lerLimites((n) => bons[n]);
  assert.ok("p" in r);
  assert.deepEqual(r.p.max_segundos, 600);
  assert.equal(Object.keys(r.p).length, 8);
  assert.deepEqual(lerLimites((n) => (n === "teto_eur_mes" ? "muito" : bons[n])), { erro: "teto_eur_mes" });
});

test("vozes: as quatro, diferentes; o id colado vale mais", () => {
  const campos = (c: Record<string, unknown>) => lerVozes((n) => c[n]);
  assert.deepEqual(campos(VOZES), { vozes: VOZES });
  assert.deepEqual(campos({ ...VOZES, voz2_id: " outraSintetica " }), { vozes: { ...VOZES, voz2: "outraSintetica" } });
  assert.deepEqual(campos({ ...VOZES, voz3: undefined }), { erro: "voz" });
  assert.deepEqual(campos({ ...VOZES, voz3_id: "../../etc" }), { erro: "voz" });
  assert.deepEqual(campos({ ...VOZES, voz3: VOZES.voz1 }), { erro: "vozes_iguais" });
});

test("línguas: só as que o servidor já sabe preparar", () => {
  assert.deepEqual(lerLinguas(["pt-PT", "pt-PT"]), { linguas: ["pt-PT"] });
  assert.deepEqual(lerLinguas(["pt-PT", "en-GB"]), { erro: "lingua_por_preparar" });
  assert.deepEqual(lerLinguas([]), { erro: "linguas" });
  assert.deepEqual(lerLinguas(["fr-FR"]), { erro: "linguas" });
});

test("segredos: o formato de cada um, e nada de nomes inventados", () => {
  const chave = "sintetica_".repeat(3);
  assert.deepEqual(lerSegredo("elevenlabs", ` ${chave} `), { nome: "elevenlabs", valor: chave });
  assert.equal(lerSegredo("elevenlabs", "curta"), null);
  assert.equal(lerSegredo("elevenlabs", `${chave} com espaços`), null);
  assert.equal(lerSegredo("modelo", chave), null); // são precisos 43
  assert.ok(lerSegredo("modelo", "s".repeat(43)));
  assert.equal(lerSegredo("outro", chave), null);
  assert.equal(lerSegredo("elevenlabs", null), null);
});

test("pergunta do ensaio", () => {
  assert.equal(lerPergunta("  Como foram\nos pneus? "), "Como foram os pneus?");
  assert.equal(lerPergunta("   "), null);
  assert.equal(lerPergunta("a".repeat(301)), null);
  assert.equal(lerPergunta(undefined), null);
});

test("data do treino: hora de Lisboa, no verão e no inverno, nunca no futuro", () => {
  const agora = new Date("2026-12-25T00:00:00Z");
  assert.equal(lerQuando("2026-12-24T10:00", agora), "2026-12-24T10:00:00.000Z");
  assert.equal(lerQuando("2026-07-01T10:00", agora), "2026-07-01T09:00:00.000Z");
  assert.equal(paraCampo(new Date("2026-07-01T09:00:00Z")), "2026-07-01T10:00");
  // A hora que não existe na mudança para o verão.
  assert.equal(lerQuando("2026-03-29T01:30", agora), null);
  for (const mau of ["2026-12-25T00:01", "2026-02-31T10:00", "2026-12-24", "ontem", "", null]) assert.equal(lerQuando(mau, agora), null, String(mau));
});

test("estado: só o que a página usa, e nunca um segredo", () => {
  const e = estado({
    vozes: { "pt-PT": VOZES, "en-GB": { engenheiro: "x" } }, agentes: { "pt-PT": "agenteSintetico" },
    segredos_em: { elevenlabs: "2026-12-24T10:00:00Z", modelo: 3 }, segredo_modelo_id: "sintetico", webhook_id: "sintetico",
  }, { segredos: { elevenlabs: true, modelo: "sim", webhook: false } });
  assert.deepEqual(e.vozes, { "pt-PT": VOZES });
  assert.deepEqual(e.agentes, ["pt-PT"]);
  assert.deepEqual(e.segredos.elevenlabs, { guardado: true, em: "2026-12-24T10:00:00Z" });
  assert.deepEqual(e.segredos.modelo, { guardado: false, em: null });
  assert.equal(e.agentePorAtualizar, false);
  assert.deepEqual(e.mes, { segundos: 90, eur: 0.4, chamadas: 2 });
  assert.ok(!JSON.stringify(e).includes("webhook_id"));
  assert.equal(lerEstado(null), null);
  assert.equal(lerEstado([]), null);
  assert.equal(lerEstado({ ...bruto(), falta: undefined }), null);
  assert.equal(lerEstado(bruto({ max_segundos: "600" })), null);
});

test("o que falta: por ordem, no passo certo", () => {
  assert.deepEqual(oQueFalta(estado()), ["treino", "chave", "vozes", "agente"]);
  assert.deepEqual(oQueFalta(estado({}, { falta: ["ronda"] })), ["espera"]);
  const comChave = { segredos: { elevenlabs: true, modelo: false, webhook: false } };
  assert.deepEqual(oQueFalta(estado({}, { ...comChave, falta: ["segredos"] })), ["agente"]);
  assert.deepEqual(oQueFalta(estado({}, { falta: [] })), []);
  assert.deepEqual(oQueFalta(estado({}, { falta: ["novidade"] })), ["outro"]);
  // O segredo do modelo mudou: há agente, mas é preciso aplicá-lo outra vez.
  assert.deepEqual(oQueFalta(estado({ agentes: { "pt-PT": "agenteSintetico" } }, { falta: [] })), ["agente"]);
});

test("passo aberto: o pedido, o primeiro que falta ou o de ligar", () => {
  assert.equal(passoAberto("limites", estado()), "limites");
  assert.equal(passoAberto("inventado", estado()), "treino");
  assert.equal(passoAberto(undefined, estado({}, { falta: ["ronda"] })), "ligar");
  assert.equal(passoAberto(undefined, estado({ ligada: true }, { falta: [] })), null);
  assert.equal(numeroDoPasso("treino"), 1);
  assert.equal(numeroDoPasso("ligar"), 8);
});

test("percentagem do teto", () => {
  assert.equal(percentagem(630, 900), 70);
  assert.equal(percentagem(0, 0), 100);
  assert.equal(percentagem(1000, 900), 111);
});

test("erros: cada um com a sua mensagem, nunca a do servidor", () => {
  assert.deepEqual(["P0001", "22023", "42501", "PGRST202", undefined].map(erroDaBase), ["falta", "valor", "sessao", "migracao", "falhou"]);
  assert.equal(erroDaFuncao({ status: 0, corpo: null }), "tempo");
  assert.equal(erroDaFuncao({ status: 403, corpo: { erro: "sem_permissao" } }), "sessao");
  assert.equal(erroDaFuncao({ status: 404, corpo: null }), "funcao");
  assert.equal(erroDaFuncao({ status: 503, corpo: { erro: "desligada" } }), "desligada");
  assert.equal(erroDaFuncao({ status: 502, corpo: { erro: "falhou" } }), "falhou");
});

test("falas do ensaio, por quem fala", () => {
  assert.deepEqual(falasDoEnsaio("Olá. <Pneus>Aqueceram bem.</Pneus> Vamos à curva 4?"), [
    { quem: null, texto: "Olá." }, { quem: "Pneus", texto: "Aqueceram bem." }, { quem: null, texto: "Vamos à curva 4?" },
  ]);
  assert.deepEqual(falasDoEnsaio("Só o engenheiro."), [{ quem: null, texto: "Só o engenheiro." }]);
  assert.deepEqual(falasDoEnsaio("<Pneus>Cortado"), [{ quem: null, texto: "Cortado" }]);
  assert.deepEqual(falasDoEnsaio(""), []);
});

test("vozes para escolher: as propostas primeiro", () => {
  const v = (nome: string) => ({ nome });
  const r = agruparVozes([v("Zé"), v("Carlos - Radio Narrator"), v("Ana"), v("Chris - Sintética"), v("Christina")]);
  assert.deepEqual(r.propostas.map((x) => x.nome), ["Chris - Sintética", "Carlos - Radio Narrator"]);
  assert.deepEqual(r.outras.map((x) => x.nome), ["Ana", "Christina", "Zé"]);
});
