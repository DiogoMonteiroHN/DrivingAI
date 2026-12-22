import { test } from "node:test";
import assert from "node:assert/strict";
import { estadoCampeonato, lerDataUtc, lerMotivo, lerPaises, lerRegiao, lerPontos, validarCampeonato, validarRonda, type Ronda } from "./campeonatos.ts";

const r = (inicio: string, fim: string): Ronda => ({
  campeonato_id: 1, numero: 1, pista: "pista:10", condicao: "seco", inicio, fim, tempo_minimo_ms: 60000,
});

test("estado pelo calendário", () => {
  const agora = new Date("2026-12-20T12:00:00Z");
  assert.equal(estadoCampeonato([], agora), "sem-calendario");
  assert.equal(estadoCampeonato([r("2026-12-21T00:00:00Z", "2026-12-22T00:00:00Z")], agora), "por-comecar");
  assert.equal(estadoCampeonato([r("2026-12-19T00:00:00Z", "2026-12-21T00:00:00Z")], agora), "a-decorrer");
  assert.equal(estadoCampeonato([r("2026-12-01T00:00:00Z", "2026-12-02T00:00:00Z"), r("2026-12-25T00:00:00Z", "2026-12-26T00:00:00Z")], agora), "a-decorrer");
  assert.equal(estadoCampeonato([r("2026-12-01T00:00:00Z", "2026-12-20T12:00:00Z")], agora), "acabado");
});

test("pontos, países e motivos", () => {
  assert.deepEqual(lerPontos("25, 18 15;12"), [25, 18, 15, 12]);
  assert.equal(lerPontos(""), null);
  assert.equal(lerPontos("25, -1"), null);
  assert.equal(lerPontos("1001"), null);
  assert.deepEqual(lerPaises("pt, es ES"), ["ES", "PT"]);
  assert.equal(lerPaises("PRT"), null);
  assert.equal(lerPaises(""), null);
  assert.equal(lerMotivo("pais"), "pais");
  assert.equal(lerMotivo("x"), null);
  assert.equal(lerMotivo("regiao"), "regiao");
  assert.equal(lerMotivo("regiao_recente"), "regiao_recente");
});

test("datas do formulário em UTC", () => {
  assert.equal(lerDataUtc("2026-12-21T18:30")?.toISOString(), "2026-12-21T18:30:00.000Z");
  assert.equal(lerDataUtc("2026-02-30T10:00"), null);
  assert.equal(lerDataUtc("2026-12-21"), null);
});

test("formulário do campeonato", () => {
  const niveis = ["kart", "nacional"] as const;
  const base = { nome: "Ibérico", jogo: "f1-25", carro: "f1", paises: "PT ES", nivel: "", seguranca_minima: "", pontos: "10 6 4", pilotos_por_pais: "3" };
  const ok = validarCampeonato(base, niveis);
  assert.ok(ok.ok);
  if (ok.ok) {
    assert.deepEqual(ok.valores.paises, ["ES", "PT"]);
    assert.equal(ok.valores.nivel, null);
    assert.equal(ok.valores.seguranca_minima, null);
  }
  assert.deepEqual(validarCampeonato({ ...base, nome: "x" }, niveis), { ok: false, campo: "nome" });
  assert.deepEqual(validarCampeonato({ ...base, nivel: "elite" }, niveis), { ok: false, campo: "nivel" });
  assert.deepEqual(validarCampeonato({ ...base, seguranca_minima: "101" }, niveis), { ok: false, campo: "seguranca_minima" });
  assert.deepEqual(validarCampeonato({ ...base, pilotos_por_pais: "0" }, niveis), { ok: false, campo: "pilotos_por_pais" });
  assert.deepEqual(validarCampeonato({ ...base, paises: "Portugal" }, niveis), { ok: false, campo: "paises" });
});

test("formulário da ronda", () => {
  const agora = new Date("2026-12-20T12:00:00Z");
  const base = { numero: "1", pista: "pista:10", condicao: "seco", inicio: "2026-12-21T18:00", fim: "2026-12-28T18:00", tempo_minimo: "80" };
  const ok = validarRonda(base, agora);
  assert.ok(ok.ok);
  if (ok.ok) assert.equal(ok.valores.tempo_minimo_ms, 80000);
  assert.deepEqual(validarRonda({ ...base, inicio: "2026-12-20T11:00" }, agora), { ok: false, campo: "inicio" });
  assert.deepEqual(validarRonda({ ...base, fim: "2026-12-21T17:00" }, agora), { ok: false, campo: "fim" });
  assert.deepEqual(validarRonda({ ...base, fim: "2027-02-21T17:00" }, agora), { ok: false, campo: "fim" });
  assert.deepEqual(validarRonda({ ...base, numero: "51" }, agora), { ok: false, campo: "numero" });
});

test("região do campeonato regional", () => {
  assert.equal(lerRegiao("", ["PT"]), null);
  assert.equal(lerRegiao(null, ["PT"]), null);
  assert.deepEqual(lerRegiao("PT:03", ["PT"]), { pais: "PT", codigo: "03" });
  assert.deepEqual(lerRegiao("ES:LE", ["ES"]), { pais: "ES", codigo: "LE" });
  assert.equal(lerRegiao("PT:03", ["ES"]), "erro", "região de outro país");
  assert.equal(lerRegiao("PT:03", ["ES", "PT"]), "erro", "só com um país");
  assert.equal(lerRegiao("PT:03; drop", ["PT"]), "erro");
  assert.equal(lerRegiao("pt:03", ["PT"]), "erro");
});
