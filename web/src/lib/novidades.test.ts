import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { lerNovidades, textoAviso } from "./novidades.ts";

const modelos = {
  licenca_nivel: "Subiste para o nível {nivel}.",
  pc_ligado: "Um PC novo ficou ligado à tua conta.",
  equipa_entrou: "{nome} entrou na tua equipa.",
  beta_decisao: "Entraste na beta fechada.",
  beta_recusado: "Não entraste na beta.",
  beta_terminado: "A beta terminou.",
  recompensa: "Ganhaste {dias} dias.",
  recompensa_convite: "Convite: {dias} dias.",
  recompensa_campeonato: "{posicao}.º no campeonato: {dias} dias.",
  recompensa_desafio: "{posicao}.º no desafio: {dias} dias.",
  plano_pago: "Tens o {plano} até {data}.",
  plano_acaba: "O teu {plano} acaba a {data}.",
  plano_equipa: "plano Equipa",
  livre_resolucao: "Pedido de livre resolução.",
  chamada_teto: "As conversas por voz já gastaram {pct}%.",
};

test("lê a resposta de minhas_novidades()", () => {
  const n = lerNovidades({
    modulos: { sessoes: 2, licenca: 0, equipa: 1, pcs: 0, admin: 0 },
    por_ler: 1,
    avisos: [{ id: 7, tipo: "equipa_entrou", modulo: "equipa", dados: { nome: "Rui" }, criado_em: "2026-12-20T18:00:00Z", lido: false }],
  });
  assert.deepEqual(n.modulos, { sessoes: 2, equipa: 1 });
  assert.equal(n.porLer, 1);
  assert.equal(n.avisos.length, 1);
  assert.equal(textoAviso(n.avisos[0], modelos, {}), "Rui entrou na tua equipa.");
});

test("ignora o que não encaixa, sem rebentar", () => {
  assert.deepEqual(lerNovidades(null), { modulos: {}, porLer: 0, avisos: [] });
  const n = lerNovidades({
    modulos: { sessoes: -3, outro: 9, equipa: "2" },
    por_ler: Number.NaN,
    avisos: [{ id: "x" }, { id: 1, tipo: "hack", modulo: "sessoes", criado_em: "x" }, 5],
  });
  assert.deepEqual(n, { modulos: {}, porLer: 0, avisos: [] });
});

test("nível da licença com o nome da língua", () => {
  const [a] = lerNovidades({
    avisos: [{ id: 1, tipo: "licenca_nivel", modulo: "licenca", dados: { nivel: "iniciacao" }, criado_em: "2026-12-20T18:00:00Z", lido: true }],
  }).avisos;
  assert.equal(textoAviso(a, modelos, { iniciacao: "Iniciação" }), "Subiste para o nível Iniciação.");
  assert.equal(a.lido, true);
});

test("aviso da beta: um texto por decisão, no módulo O meu plano", () => {
  const n = lerNovidades({ avisos: [
    { id: 8, tipo: "beta_decisao", modulo: "plano", dados: { estado: "ativo" }, criado_em: "2026-12-21T10:00:00Z", lido: false },
    { id: 9, tipo: "beta_decisao", modulo: "plano", dados: { estado: "recusado" }, criado_em: "2026-12-21T10:00:00Z", lido: false },
    { id: 10, tipo: "beta_decisao", modulo: "plano", dados: { estado: "terminado" }, criado_em: "2026-12-21T10:00:00Z", lido: false },
  ] }).avisos;
  assert.deepEqual(n.map((a) => textoAviso(a, modelos, {})), ["Entraste na beta fechada.", "Não entraste na beta.", "A beta terminou."]);
});

test("recompensas: um texto por tipo, com os dias e o lugar", () => {
  const av = lerNovidades({
    avisos: [
      { id: 1, tipo: "recompensa", modulo: "plano", dados: { tipo: "convite", dias: 30 }, criado_em: "2026-12-21T10:00:00Z", lido: false },
      { id: 2, tipo: "recompensa", modulo: "plano", dados: { tipo: "campeonato", dias: 14, posicao: 2 }, criado_em: "2026-12-21T10:00:00Z", lido: false },
      { id: 3, tipo: "recompensa", modulo: "plano", dados: { tipo: "desafio", dias: 7, posicao: 1 }, criado_em: "2026-12-21T10:00:00Z", lido: false },
      { id: 4, tipo: "recompensa", modulo: "plano", dados: { tipo: "desafio", dias: 7 }, criado_em: "2026-12-21T10:00:00Z", lido: false },
      { id: 5, tipo: "recompensa", modulo: "plano", dados: { tipo: "outro", dias: "$&" }, criado_em: "2026-12-21T10:00:00Z", lido: false },
    ],
  }).avisos;
  const m = modelos as unknown as Parameters<typeof textoAviso>[1];
  assert.deepEqual(av.map((a) => textoAviso(a, m, {})), [
    "Convite: 30 dias.", "2.º no campeonato: 14 dias.", "1.º no desafio: 7 dias.", "Ganhaste 7 dias.", "Ganhaste  dias.",
  ]);
});

test("plano pago por referência e plano a acabar", () => {
  const aviso = (tipo: string, dados: unknown) => lerNovidades({ avisos: [{ id: 1, tipo, modulo: "plano", dados, criado_em: "2026-12-22T10:00:00Z", lido: false }] }).avisos[0];
  assert.equal(textoAviso(aviso("plano_pago", { plano: "pro", ate: "2027-01-22T10:00:00+00:00" }), modelos, {}), "Tens o Pro até 2027-01-22.");
  assert.equal(textoAviso(aviso("plano_acaba", { plano: "equipa", ate: "2027-01-22T10:00:00Z" }), modelos, {}, () => "22 de janeiro"), "O teu plano Equipa acaba a 22 de janeiro.");
  assert.equal(textoAviso(aviso("plano_acaba", { plano: "pro" }), modelos, {}), "O teu Pro acaba a .");
});

test("teto das conversas por voz: a percentagem vem do aviso, com texto nas 4 línguas", () => {
  const [a] = lerNovidades({
    modulos: { admin: 1 }, por_ler: 1,
    avisos: [{ id: 1, tipo: "chamada_teto", modulo: "admin", dados: { pct: 70 }, criado_em: "2026-12-24T10:00:00Z", lido: false }],
  }).avisos;
  assert.equal(textoAviso(a, modelos, {}), "As conversas por voz já gastaram 70%.");
  for (const l of ["pt", "br", "es", "en"]) {
    const t = JSON.parse(readFileSync(new URL(`../i18n/dictionaries/${l}.json`, import.meta.url), "utf8")).painel.avisosTipos;
    assert.match(textoAviso(a, t, {}), /70\s?%/, l);
    assert.doesNotMatch(t.chamada_teto, /chamada|llamada|\bcall/i, l);
  }
});
