import { test } from "node:test";
import assert from "node:assert/strict";
import { eSegunda, janela, lerNivel, lerPais, maiorMelhoria, segundaDe, validarDesafio, type LinhaClassificacao } from "./desafio-semanal.ts";

test("segunda-feira válida", () => {
  assert.equal(eSegunda("2026-12-21"), true);
  assert.equal(eSegunda("2026-12-22"), false);
  assert.equal(eSegunda("2026-02-30"), false);
  assert.equal(eSegunda("21-12-2026"), false);
  assert.equal(eSegunda(null), false);
});

test("semana de segunda a segunda, em UTC", () => {
  const { inicio, fim } = janela("2026-12-21");
  assert.equal(inicio.toISOString(), "2026-12-21T00:00:00.000Z");
  assert.equal(fim.toISOString(), "2026-12-28T00:00:00.000Z");
  assert.equal(segundaDe(new Date("2026-12-20T23:59:59Z")), "2026-12-14");
  assert.equal(segundaDe(new Date("2026-12-21T00:00:00Z")), "2026-12-21");
  assert.equal(segundaDe(new Date("2026-12-27T12:00:00Z")), "2026-12-21");
});

test("filtros do endereço", () => {
  assert.equal(lerPais("pt"), "PT");
  assert.equal(lerPais("PRT"), null);
  assert.equal(lerPais(["PT"]), null);
  const niveis = ["kart", "nacional"] as const;
  assert.equal(lerNivel("nacional", niveis), "nacional");
  assert.equal(lerNivel("superlicenca", niveis), null);
});

const l = (posicao: number, melhoria_ms: number): LinhaClassificacao => ({
  posicao, nome_publico: `p${posicao}`, melhor_ms: 90000 + posicao, voltas: 3, melhoria_ms,
  pais: null, nivel: null, eu: false, total: 3,
});

test("maior melhoria: a maior, e no empate o mais bem classificado", () => {
  assert.equal(maiorMelhoria([l(1, 0), l(2, 500), l(3, 900)])?.posicao, 3);
  assert.equal(maiorMelhoria([l(1, 900), l(2, 900)])?.posicao, 1);
  assert.equal(maiorMelhoria([l(1, 0)]), null);
  assert.equal(maiorMelhoria([]), null);
});

test("formulário do Super Admin: só semanas futuras e valores válidos", () => {
  const agora = new Date("2026-12-20T22:00:00Z");
  const base = { semana: "2026-12-21", jogo: "f1-25", pista: "pista:10", carro: "f1", condicao: "chuva-fraca", tempo_minimo: "100,5" };
  const r = validarDesafio(base, agora);
  assert.ok(r.ok);
  if (r.ok) assert.equal(r.valores.tempo_minimo_ms, 100500);
  assert.deepEqual(validarDesafio({ ...base, semana: "2026-12-14" }, agora), { ok: false, campo: "semana" });
  assert.deepEqual(validarDesafio({ ...base, semana: "2026-12-22" }, agora), { ok: false, campo: "semana" });
  assert.deepEqual(validarDesafio({ ...base, pista: "Spa" }, agora), { ok: false, campo: "pista" });
  assert.deepEqual(validarDesafio({ ...base, condicao: "neve" }, agora), { ok: false, campo: "condicao" });
  assert.deepEqual(validarDesafio({ ...base, tempo_minimo: "5" }, agora), { ok: false, campo: "tempo_minimo" });
  assert.deepEqual(validarDesafio({ ...base, jogo: "acc" }, agora), { ok: false, campo: "jogo" });
  assert.deepEqual(validarDesafio({ ...base, carro: "" }, agora), { ok: false, campo: "carro" });
});
