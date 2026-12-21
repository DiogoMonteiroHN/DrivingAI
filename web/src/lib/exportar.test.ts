import assert from "node:assert/strict";
import { test } from "node:test";
import { celula, erroExportar, ficheirosDoPiloto, nomeFicheiro, tempo, voltasCsv } from "./exportar.ts";

const EU = "00000000-0000-0000-0000-0000000000a1";
const OUTRO = "00000000-0000-0000-0000-0000000000b2";

test("células de CSV: aspas, separadores e fórmulas", () => {
  assert.equal(celula(null), "");
  assert.equal(celula(90500), "90500");
  assert.equal(celula(-3), "-3");
  assert.equal(celula('Spa "Francorchamps", BE'), '"Spa ""Francorchamps"", BE"');
  assert.equal(celula("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
  assert.equal(celula("@soma"), "'@soma");
  assert.equal(celula("+351"), "'+351");
});

test("tempo m:ss.mmm", () => {
  assert.equal(tempo(83456), "1:23.456");
  assert.equal(tempo(58031), "0:58.031");
  assert.equal(tempo(null), "");
});

test("CSV das voltas com a sessão de cada uma", () => {
  const csv = voltasCsv({
    sessions: [{ id: "s1", created_at: "2026-12-20T10:00:00Z", jogo: "f1-25", pista: "pista:5", carro: "f1", tipo_sessao: "treino" }],
    laps: [{ session_id: "s1", numero: 1, tempo_ms: 90500, valida: true, ficheiro_storage: `laps/${EU}/s1/1.zst` }],
  });
  const [cab, l1] = csv.replace(/^\uFEFF/, "").trim().split("\r\n");
  assert.ok(cab.startsWith("sessao,data,jogo,pista"));
  assert.equal(l1, `s1,2026-12-20T10:00:00Z,f1-25,pista:5,f1,treino,1,1:30.500,90500,,,,true,,,laps/${EU}/s1/1.zst`);
  assert.equal(voltasCsv({}), "\uFEFF" + cab + "\r\n", "sem voltas: só o cabeçalho");
});

test("ficheiros: só os da pasta do próprio", () => {
  const f = ficheirosDoPiloto({
    laps: [
      { ficheiro_storage: `laps/${EU}/s1/1.zst` },
      { ficheiro_storage: `laps/${OUTRO}/s9/1.zst` },
      { ficheiro_storage: `laps/${EU}/../${OUTRO}/1.zst` },
      { ficheiro_storage: null },
    ],
    clips: [{ id: "11111111-2222-3333-4444-555555555555" }, { id: "../x" }],
  }, EU);
  assert.deepEqual(f, [
    { bucket: "laps", caminho: `${EU}/s1/1.zst` },
    { bucket: "clips", caminho: `${EU}/11111111-2222-3333-4444-555555555555.mp4` },
  ]);
});

test("erros e nome do ficheiro", () => {
  assert.equal(erroExportar("reentrar"), "reentrar");
  assert.equal(erroExportar("permission denied for function"), "falhou");
  assert.equal(erroExportar(undefined), "falhou");
  assert.equal(nomeFicheiro("csv", new Date("2026-12-21T15:00:00Z")), "lapsmate-dados-2026-12-21.csv");
  assert.equal(nomeFicheiro("links", new Date("2026-12-21T15:00:00Z")), "lapsmate-dados-2026-12-21.txt");
});
