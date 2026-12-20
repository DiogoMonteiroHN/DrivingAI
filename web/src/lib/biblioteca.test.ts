import assert from "node:assert/strict";
import { test } from "node:test";
import { condicaoDaSessao, lerFiltros, lerIdSetup, lerNota, lerPartilha, linhasDoSetup, textoDoSetup, tipoDaSessao } from "./biblioteca.ts";

test("filtros do endereço", () => {
  assert.deepEqual(lerFiltros({ pista: "5", condicao: "seco", tipo: "corrida", ordem: "copias" }),
    { pista: "pista:5", condicao: "seco", tipo: "corrida", ordem: "copias" });
  assert.deepEqual(lerFiltros({ pista: "x", condicao: "neve", tipo: ["a"], ordem: "nada" }),
    { pista: null, condicao: null, tipo: null, ordem: "tempo" });
  assert.equal(lerFiltros({ pista: "1234" }).pista, null);
});

test("linhas do setup", () => {
  assert.deepEqual(linhasDoSetup({ asa_frente: 30, ok: true, pneus_psi: { te: 22.5, x: "y" }, mau: "texto" }),
    [["asa_frente", 30], ["ok", true], ["pneus_psi", [["te", 22.5]]]]);
  assert.deepEqual(linhasDoSetup(null), []);
  assert.deepEqual(linhasDoSetup([1]), []);
});

test("condição e tipo sugeridos pela sessão", () => {
  assert.equal(condicaoDaSessao({ inicio: "seco-quente" }), "seco");
  assert.equal(condicaoDaSessao({ inicio: "chuva-forte" }), "chuva-forte");
  assert.equal(condicaoDaSessao({ condicao: "chuva-fraca", inicio: "seco" }), "chuva-fraca");
  assert.equal(condicaoDaSessao({ inicio: "desconhecida" }), null);
  assert.equal(condicaoDaSessao(null), null);
  assert.equal(condicaoDaSessao([1]), null);
  assert.equal(tipoDaSessao("qualificacao"), "qualificacao");
  assert.equal(tipoDaSessao("sprint"), "corrida");
  assert.equal(tipoDaSessao("treino"), null);
});

test("pedido de partilha validado", () => {
  const f = (o: Record<string, string>) => ({ get: (k: string) => o[k] ?? null });
  const sessao = "0F8FAD5B-D9CB-469F-A165-70867728950E";
  assert.deepEqual(lerPartilha(f({ sessao, volta: "3", condicao: "seco", tipo: "corrida" })),
    { sessao: sessao.toLowerCase(), volta: 3, condicao: "seco", tipo: "corrida" });
  assert.equal(lerPartilha(f({ sessao: "x", volta: "3", condicao: "seco", tipo: "corrida" })), null);
  assert.equal(lerPartilha(f({ sessao, volta: "3.5", condicao: "seco", tipo: "corrida" })), null);
  assert.equal(lerPartilha(f({ sessao, volta: "", condicao: "seco", tipo: "corrida" })), null);
  assert.equal(lerPartilha(f({ sessao, volta: "501", condicao: "seco", tipo: "corrida" })), null);
  assert.equal(lerPartilha(f({ sessao, volta: "3", condicao: "neve", tipo: "corrida" })), null);
  assert.equal(lerPartilha(f({ sessao, volta: "3", condicao: "seco", tipo: "treino" })), null);
});

test("nota e id do setup", () => {
  assert.equal(lerNota("4"), 4);
  for (const mau of ["0", "6", "2.5", "", null, 3]) assert.equal(lerNota(mau), null);
  assert.equal(lerIdSetup("0F8FAD5B-D9CB-469F-A165-70867728950E"), "0f8fad5b-d9cb-469f-a165-70867728950e");
  assert.equal(lerIdSetup("1; drop"), null);
});

test("setup em texto para levar para o jogo", () => {
  assert.equal(
    textoDoSetup({ asa_frente: 30, pneus_psi: { te: 22.5, td: 23 }, x: true }, { asa_frente: "Asa da frente", pneus_psi: "Pneus", te: "TE", td: "TD" }, ","),
    "Asa da frente: 30\nPneus: TE 22,5, TD 23\nx: ✓",
  );
  assert.equal(textoDoSetup(null, {}, ","), "");
});
