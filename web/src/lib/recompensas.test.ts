import { test } from "node:test";
import assert from "node:assert/strict";
import { lerDefinicao, lerRecompensas, lerRegras, preencher, proAte, textoRegra } from "./recompensas.ts";

test("lê minhas_recompensas e ignora o que não encaixa", () => {
  const l = lerRecompensas([
    { tipo: "desafio", dias: 7, inicio: "2026-12-21T10:00:00Z", ate: "2026-12-28T10:00:00Z", posicao: 1, ronda: null, descricao: "2026-12-14" },
    { tipo: "convite", dias: 30, inicio: "2026-12-28T10:00:00Z", ate: "2027-01-27T10:00:00Z", posicao: null },
    { tipo: "hack", dias: 7, inicio: "2026-12-21T10:00:00Z", ate: "2026-12-28T10:00:00Z" },
    { tipo: "convite", dias: 0, inicio: "2026-12-21T10:00:00Z", ate: "2026-12-28T10:00:00Z" },
    { tipo: "convite", dias: 7, inicio: "x", ate: "2026-12-28T10:00:00Z" },
    null, 5,
  ]);
  assert.equal(l.length, 2);
  assert.equal(l[0].posicao, 1);
  assert.equal(l[1].descricao, null);
  assert.deepEqual(lerRecompensas(null), []);
});

test("Pro até ao fim do último período que ainda não acabou", () => {
  const l = lerRecompensas([
    { tipo: "desafio", dias: 7, inicio: "2026-12-01T00:00:00Z", ate: "2026-12-08T00:00:00Z" },
    { tipo: "convite", dias: 30, inicio: "2026-12-08T00:00:00Z", ate: "2027-01-07T00:00:00Z" },
  ]);
  assert.equal(proAte(l, Date.parse("2026-12-22T00:00:00Z")), "2027-01-07T00:00:00Z");
  assert.equal(proAte(l, Date.parse("2027-02-01T00:00:00Z")), null);
  assert.equal(proAte([], Date.now()), null);
  // Ainda não começou (depois do período já pago): não conta.
  assert.equal(proAte(l, Date.parse("2026-11-01T00:00:00Z")), null);
});

test("regras públicas: só as completas", () => {
  const r = lerRegras([
    { tipo: "desafio", dias: 7, top_n: 3, min_participantes: 10, ligado_desde: "2026-12-21T10:00:00Z" },
    { tipo: "campeonato", dias: 7, top_n: null, min_participantes: 10, ligado_desde: "2026-12-21T10:00:00Z" },
    { tipo: "convite", dias: 30, limite_30_dias: 5, dias_pagos_min: 14, ligado_desde: "2026-12-21T10:00:00Z" },
  ]);
  assert.deepEqual(Object.keys(r).sort(), ["convite", "desafio"]);
  assert.equal(textoRegra(r.desafio!, { convite: "", campeonato: "", desafio: "Top {top}: {dias} dias (mín. {min}, desde {desde})" }, "21/12"),
    "Top 3: 7 dias (mín. 10, desde 21/12)");
  assert.equal(textoRegra(r.convite!, { convite: "{dias} por convidado, {pagos} dias pagos, até {limite}", campeonato: "", desafio: "" }, ""),
    "30 por convidado, 14 dias pagos, até 5");
});

test("preencher não interpreta $& nem chaves desconhecidas", () => {
  assert.equal(preencher("{nome} ({x})", { nome: "A$&B" }), "A$&B ({x})");
});

function form(o: Record<string, string>) {
  const f = new FormData();
  for (const [k, v] of Object.entries(o)) f.set(k, v);
  return f;
}

test("formulário do Super Admin", () => {
  assert.deepEqual(lerDefinicao(form({ tipo: "desafio", ligado: "sim", dias: "7", top: "3", min: "10", limite: "5" })), {
    p_tipo: "desafio", p_ligado: true, p_dias: 7, p_top_n: 3, p_min_participantes: 10, p_limite_30_dias: null, p_dias_pagos_min: null,
  });
  assert.deepEqual(lerDefinicao(form({ tipo: "convite", dias: "", pagos: "14", limite: "" })), {
    p_tipo: "convite", p_ligado: false, p_dias: null, p_top_n: null, p_min_participantes: null, p_limite_30_dias: null, p_dias_pagos_min: 14,
  });
  assert.equal(lerDefinicao(form({ tipo: "convite", dias: "7", pagos: "10" })), null, "menos de 14 dias pagos");
  assert.equal(lerDefinicao(form({ tipo: "desafio", dias: "1.5" })), null, "decimal");
  assert.equal(lerDefinicao(form({ tipo: "desafio", dias: "366" })), null, "acima do máximo");
  assert.equal(lerDefinicao(form({ tipo: "desafio", dias: "-1" })), null, "negativo");
  assert.equal(lerDefinicao(form({ tipo: "outro", dias: "7" })), null, "tipo");
});
