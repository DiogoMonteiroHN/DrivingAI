import { test } from "node:test";
import assert from "node:assert/strict";
import { lerNovidades, textoAviso } from "./novidades.ts";

const modelos = {
  licenca_nivel: "Subiste para o nível {nivel}.",
  pc_ligado: "Um PC novo ficou ligado à tua conta.",
  equipa_entrou: "{nome} entrou na tua equipa.",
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
