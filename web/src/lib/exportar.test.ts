import assert from "node:assert/strict";
import { test } from "node:test";
import { celula, corpoJson, erroExportar, ficheirosDoPiloto, nomeFicheiro, origemDoSite, pedidoExportar, tempo, voltasCsv } from "./exportar.ts";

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
  const dados = {
    sessions: [{ id: "s1", created_at: "2026-12-20T10:00:00Z", jogo: "f1-25", pista: "pista:5", carro: "f1", tipo_sessao: "treino" }],
    laps: [{ id: "v1", session_id: "s1", numero: 1, tempo_ms: 90500, valida: true, ficheiro_storage: `laps/${EU}/s1/1.zst` }],
  };
  const csv = voltasCsv(dados, new Set(["v1"]));
  const [cab, l1] = csv.replace(/^\uFEFF/, "").trim().split("\r\n");
  assert.ok(cab.startsWith("sessao,data,jogo,pista"));
  assert.equal(l1, `s1,2026-12-20T10:00:00Z,f1-25,pista:5,f1,treino,1,1:30.500,90500,,,,true,,,laps/${EU}/s1/1.zst,F1 2026`);
  const f2 = voltasCsv({ sessions: [{ id: "s2", jogo: "f1-25", carro: "f2" }], laps: [{ session_id: "s2", numero: 1 }] });
  assert.ok(f2.trimEnd().endsWith(",F2"), f2);
  // Uma volta de F1 de uma sessão antiga pode ser de F2: o nome não diz F1 2026.
  assert.ok(voltasCsv(dados).trimEnd().endsWith(".zst,Categoria por confirmar"));
  assert.equal(voltasCsv({}), "\uFEFF" + cab + "\r\n", "sem voltas: só o cabeçalho");
});

test("ficheiros: só os da pasta do próprio", () => {
  const f = ficheirosDoPiloto({
    laps: [`laps/${EU}/s1/1.zst`, `laps/${OUTRO}/s9/1.zst`, `laps/${EU}/../${OUTRO}/1.zst`, null, `clips/${EU}/x.mp4`],
    telemetria: [`telemetria/${EU}/s1/1.zst`, `telemetria/${OUTRO}/s9/1.zst`, `telemetria/${EU}/../${OUTRO}/1.zst`, `laps/${EU}/s1/1.zst`, 7],
    clips: ["11111111-2222-3333-4444-555555555555", "../x", 5],
  }, EU);
  assert.deepEqual(f, [
    { bucket: "laps", caminho: `${EU}/s1/1.zst` },
    { bucket: "telemetria", caminho: `${EU}/s1/1.zst` },
    { bucket: "clips", caminho: `${EU}/11111111-2222-3333-4444-555555555555.mp4` },
  ]);
});

test("base de dados ainda sem a telemetria completa: só as voltas e os clips", () => {
  assert.deepEqual(ficheirosDoPiloto({ laps: [`laps/${EU}/s1/1.zst`], clips: [] }, EU), [{ bucket: "laps", caminho: `${EU}/s1/1.zst` }]);
  assert.deepEqual(ficheirosDoPiloto({}, EU), []);
});

test("JSON legível enquanto couber; depois sem espaços, com os mesmos dados", () => {
  assert.equal(corpoJson({ a: [1, 2] }), '{\n "a": [\n  1,\n  2\n ]\n}');
  // Os bytes contam, não os caracteres: "é" são dois.
  assert.equal(corpoJson({ a: "é" }, 14), '{\n "a": "é"\n}');
  assert.equal(corpoJson({ a: "é" }, 13), '{"a":"é"}');
  // Uma página com 20 corridas de 22 carros e 78 voltas cabe nos 4,5 MB de uma resposta da Vercel.
  const lista = (v: number) => Array(78).fill(v);
  const voltas = { t: lista(93120), s1: lista(31200), s2: lista(34020), s3: lista(27900), ok: lista(1), meta: lista(5307840), pos: lista(12), comp: lista(17), idade: lista(23), box: lista(1), pen: lista(10) };
  const pagina = { sessao_concorrentes: Array(20).fill({ session_id: EU, dados: { v: 1, final: true, carros: Array(22).fill({ carro: 11, ia: true, voltas }) } }) };
  assert.ok(JSON.stringify(pagina, null, 1).length > 4_500_000, "com um número por linha não cabia");
  const corpo = corpoJson(pagina);
  assert.ok(corpo.length < 2_000_000, String(corpo.length));
  assert.deepEqual(JSON.parse(corpo), pagina);
});

test("pedidos válidos: formato e parte que combinam", () => {
  assert.deepEqual(pedidoExportar("json", "conta", "7"), { formato: "json", parte: "conta", pagina: 0 });
  assert.deepEqual(pedidoExportar("csv", "voltas", "3"), { formato: "csv", parte: "voltas", pagina: 3 });
  assert.deepEqual(pedidoExportar("links", "ficheiros", "x"), { formato: "links", parte: "ficheiros", pagina: 0 });
  assert.equal(pedidoExportar("csv", "conta", "0"), null);
  assert.equal(pedidoExportar("links", "voltas", "0"), null);
  assert.equal(pedidoExportar("json", "tudo", "0"), null);
  assert.deepEqual(pedidoExportar("json", "voltas", "-1"), { formato: "json", parte: "voltas", pagina: 0 });
});

test("erros e nome do ficheiro", () => {
  assert.equal(erroExportar("reentrar"), "reentrar");
  assert.equal(erroExportar("permission denied for function"), "falhou");
  assert.equal(erroExportar(undefined), "falhou");
  assert.equal(nomeFicheiro("csv", "voltas", 0, new Date("2026-12-21T15:00:00Z")), "lapsmate-2026-12-21-voltas-1.csv");
  assert.equal(nomeFicheiro("json", "conta", 0, new Date("2026-12-21T15:00:00Z")), "lapsmate-2026-12-21-conta.json");
  assert.equal(nomeFicheiro("links", "ficheiros", 2, new Date("2026-12-21T15:00:00Z")), "lapsmate-2026-12-21-ficheiros-3.txt");
});

test("origem do POST: a do pedido ou a pública configurada, nunca outra", () => {
  const interno = "http://127.0.0.1:3000/pt/conta/exportar/ficheiro";
  const site = "https://lapsmate.vercel.app";
  assert.equal(origemDoSite(null, interno, site), true, "sem Origin: fica o SameSite");
  assert.equal(origemDoSite("http://127.0.0.1:3000", interno, site), true);
  assert.equal(origemDoSite(site, interno, site), true, "atrás de um proxy");
  assert.equal(origemDoSite("https://lapsmate.vercel.app", interno, "https://lapsmate.vercel.app/qualquer/caminho"), true);
  assert.equal(origemDoSite("https://mau.example", interno, site), false);
  assert.equal(origemDoSite("null", interno, site), false);
  assert.equal(origemDoSite("https://lapsmate.vercel.app.mau.example", interno, site), false);
  assert.equal(origemDoSite(site, interno, undefined), false, "sem SITE_URL só vale a do pedido");
  assert.equal(origemDoSite(site, interno, "nada"), false);
  assert.equal(origemDoSite("http://lapsmate.vercel.app", interno, "http://lapsmate.vercel.app"), false, "SITE_URL sem https não conta");
  assert.equal(origemDoSite("http://localhost:3443", interno, "http://localhost:3443"), true);
  assert.equal(origemDoSite("null", interno, "file://localhost/x"), false, "origem opaca nunca");
});
