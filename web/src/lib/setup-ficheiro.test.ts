import assert from "node:assert/strict";
import { test } from "node:test";
import {
  descarregavel, ehSto, erroDoServidor, ficheiroDoSetup, FORMATO, importavel, ladoALado, nomeDoFicheiro, TAMANHO_MAX, textoDoFicheiro, triarFicheiro, triarTexto, VERSAO,
} from "./setup-ficheiro.ts";

const base = {
  jogo: "f1-25", carro: "f1", pista: "pista:9", condicao: "seco", tipo: "corrida", temperatura_pista: 38,
  valores: { asa_frente: 30, pneus_psi: { fe: 22.5, td: 21 } },
};

test("ficheiro de um setup: chaves do formato, por ordem, e nada mais", () => {
  const f = ficheiroDoSetup({ ...base, tempo_ms: 80000, autor: "ana", user_id: "x" } as typeof base);
  assert.ok(f);
  assert.deepEqual(Object.keys(f), ["formato", "versao", "jogo", "carro", "pista", "condicao", "tipo", "temperatura_pista", "valores"]);
  assert.equal(f.formato, FORMATO);
  assert.equal(f.versao, VERSAO);
  assert.deepEqual(f.valores, base.valores);
  // Sem tipo, tipo inválido e temperatura que não é inteira: null.
  assert.equal(ficheiroDoSetup({ ...base, tipo: null })?.tipo, null);
  assert.equal(ficheiroDoSetup({ ...base, tipo: "treino" })?.tipo, null);
  assert.equal(ficheiroDoSetup({ ...base, temperatura_pista: 30.5 })?.temperatura_pista, null);
  assert.equal(ficheiroDoSetup({ ...base, temperatura_pista: undefined })?.temperatura_pista, null);
  // Sem condição válida ou sem valores: não há ficheiro.
  assert.equal(ficheiroDoSetup({ ...base, condicao: "" }), null);
  assert.equal(ficheiroDoSetup({ ...base, condicao: "seco-quente" }), null);
  assert.equal(ficheiroDoSetup({ ...base, valores: null }), null);
  assert.equal(ficheiroDoSetup({ ...base, valores: [1] }), null);
});

test("texto do ficheiro: JSON legível que volta ao mesmo", () => {
  const f = ficheiroDoSetup(base);
  assert.ok(f);
  const texto = textoDoFicheiro(f);
  assert.ok(texto.endsWith("}\n"));
  assert.deepEqual(JSON.parse(texto), f);
  assert.ok(new TextEncoder().encode(texto).length < TAMANHO_MAX);
});

test("nome do ficheiro: só letras, números e hífenes", () => {
  assert.equal(nomeDoFicheiro({ jogo: "f1-25", pista: "pista:9", condicao: "seco" }), "lapsmate-setup-f1-25-pista-9-seco.json");
  assert.equal(nomeDoFicheiro({ jogo: "f1-25", pista: "pista:9", condicao: "chuva-fraca" }, "volta-3"),
    "lapsmate-setup-f1-25-pista-9-chuva-fraca-volta-3.json");
  // Nome público com acentos ou carateres estranhos: limpo (nunca "/" nem "..").
  assert.equal(nomeDoFicheiro({ jogo: "f1-25", pista: "pista:9", condicao: "seco" }, "../João é"), "lapsmate-setup-f1-25-pista-9-seco-joao-e.json");
  assert.match(nomeDoFicheiro({ jogo: "acc", pista: "Spa/Francorchamps <x>", condicao: "seco" }, "∞"), /^[a-z0-9-]+\.json$/);
});

test("triagem: vazio, grande, UTF-8 e JSON", async () => {
  const bytes = (s: string) => new TextEncoder().encode(s);
  assert.deepEqual(triarTexto(bytes("")), { ok: false, erro: "vazio" });
  assert.deepEqual(triarTexto(new Uint8Array(TAMANHO_MAX + 1)), { ok: false, erro: "grande" });
  assert.deepEqual(triarTexto(bytes("{")), { ok: false, erro: "json" });
  assert.deepEqual(triarTexto(new Uint8Array([0xff, 0xfe, 0x7b, 0x7d])), { ok: false, erro: "json" });
  assert.deepEqual(triarTexto(bytes('{"a": 1}')), { ok: true, json: { a: 1 } });
  // BOM do UTF-8 no início (alguns editores no Windows): aceite.
  assert.deepEqual(triarTexto(new Uint8Array([0xef, 0xbb, 0xbf, ...bytes("[]")])), { ok: true, json: [] });
  // Ficheiros (Blob/File).
  assert.deepEqual(await triarFicheiro(null), { ok: false, erro: "vazio" });
  assert.deepEqual(await triarFicheiro("texto"), { ok: false, erro: "vazio" });
  assert.deepEqual(await triarFicheiro(new Blob([])), { ok: false, erro: "vazio" });
  assert.deepEqual(await triarFicheiro(new Blob([new Uint8Array(TAMANHO_MAX + 1)])), { ok: false, erro: "grande" });
  assert.deepEqual(await triarFicheiro(new Blob(['{"x": true}'])), { ok: true, json: { x: true } });
});

test(".sto do iRacing: recusado pelo nome, antes de ler os bytes", async () => {
  assert.equal(ehSto("baseline.sto"), true);
  assert.equal(ehSto("Corrida Spa.STO"), true);
  assert.equal(ehSto("setup.sto.json"), false);
  assert.equal(ehSto("lapsmate-setup.json"), false);
  assert.equal(ehSto(undefined), false);
  // Mesmo com conteúdo JSON válido ou vazio: a mensagem é a do .sto.
  assert.deepEqual(await triarFicheiro(new File(['{"x": true}'], "baseline.sto")), { ok: false, erro: "sto" });
  assert.deepEqual(await triarFicheiro(new File([], "vazio.sto")), { ok: false, erro: "sto" });
  assert.deepEqual(await triarFicheiro(new File(['{"x": true}'], "setup.json")), { ok: true, json: { x: true } });
});

test("lado a lado: as chaves de A, depois as que só B tem, e as diferenças", () => {
  const linhas = ladoALado(
    { asa_frente: 30, asa_tras: 28, pneus_psi: { fe: 22.5, td: 21 }, ok: true },
    { asa_frente: 30, asa_tras: 29, pneus_psi: { fe: 22.5 }, lastro: 2, ok: true },
  );
  assert.deepEqual(linhas, [
    { chave: "asa_frente", sub: null, a: 30, b: 30, diferente: false },
    { chave: "asa_tras", sub: null, a: 28, b: 29, diferente: true },
    { chave: "pneus_psi", sub: "fe", a: 22.5, b: 22.5, diferente: false },
    { chave: "pneus_psi", sub: "td", a: 21, b: null, diferente: true },
    { chave: "ok", sub: null, a: true, b: true, diferente: false },
    { chave: "lastro", sub: null, a: null, b: 2, diferente: true },
  ]);
  // Só um setup (B em falta) e coisas que não são setups.
  assert.equal(ladoALado({ asa_frente: 1 }, undefined)[0].b, null);
  assert.deepEqual(ladoALado(null, [1, 2]), []);
  assert.deepEqual(ladoALado({ x: "texto", y: [1], z: { w: "a" } }, {}), []);
});

test("códigos do servidor", () => {
  assert.equal(erroDoServidor("SF001"), "formato");
  assert.equal(erroDoServidor("SF002"), "jogo");
  assert.equal(erroDoServidor("SR001"), "regras");
  assert.equal(erroDoServidor("SL001"), "limite");
  assert.equal(erroDoServidor("22P05"), "formato");
  assert.equal(erroDoServidor("22P02"), "formato");
  assert.equal(erroDoServidor("42501"), "erro");
  assert.equal(erroDoServidor(undefined), "erro");
});

test("só se exporta o que se pode voltar a importar", () => {
  assert.equal(importavel({ jogo: "f1-25", carro: "f1", pista: "pista:9" }), true);
  assert.equal(importavel({ jogo: "f1-25", carro: "carro:?", pista: "pista:9" }), false);
  assert.equal(importavel({ jogo: "f1-25", carro: "f2", pista: "pista:9" }), false, "o servidor só aceita o F1 de 2026");
  assert.equal(importavel({ jogo: "f1-25", carro: "f1", pista: "pista:-1" }), false);
  assert.equal(importavel({ jogo: "iracing", carro: "f1", pista: "pista:9" }), false);
});

test("a biblioteca não oferece um ficheiro do F1 25 que o servidor recusa", () => {
  assert.equal(descarregavel({ jogo: "f1-25", carro: "f1", pista: "pista:3" }), true);
  assert.equal(descarregavel({ jogo: "f1-25", carro: "f2", pista: "pista:3" }), false, "F2");
  assert.equal(descarregavel({ jogo: "f1-25", carro: "f1-2025", pista: "pista:3" }), false, "F1 de 2025");
  assert.equal(descarregavel({ jogo: "iracing", carro: "carro:12", pista: "Spa" }), true, "os outros jogos como antes");
});
