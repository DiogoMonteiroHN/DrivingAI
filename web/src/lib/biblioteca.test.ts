import assert from "node:assert/strict";
import { test } from "node:test";
import { condicaoDaSessao, lerFiltros, lerNivel, lerIdSetup, lerNota, lerPartilha, lerTemperatura, linhasDoSetup, temperaturaDaSessao, textoDoSetup, tipoDaSessao } from "./biblioteca.ts";

test("filtros do endereço", () => {
  assert.deepEqual(lerFiltros({ pista: "5", condicao: "seco", tipo: "corrida", ordem: "copias" }),
    { pista: "pista:5", condicao: "seco", tipo: "corrida", ordem: "copias", tmin: null, tmax: null, meuNivel: false });
  assert.deepEqual(lerFiltros({ pista: "x", condicao: "neve", tipo: ["a"], ordem: "nada" }),
    { pista: null, condicao: null, tipo: null, ordem: "tempo", tmin: null, tmax: null, meuNivel: false });
  assert.equal(lerFiltros({ pista: "1234" }).pista, null);
  const t = (q: Record<string, string>) => { const f = lerFiltros(q); return [f.tmin, f.tmax]; };
  assert.deepEqual(t({ tmin: "35", tmax: "45" }), [35, 45]);
  assert.deepEqual(t({ tmin: "45", tmax: "35" }), [35, 45], "trocado");
  assert.deepEqual(t({ tmin: "-5" }), [-5, null]);
  assert.deepEqual(t({ tmin: "71", tmax: "3.5" }), [null, null]);
  assert.equal(lerFiltros({ nivel: "meu" }).meuNivel, true);
  assert.equal(lerFiltros({ nivel: "elite" }).meuNivel, false, "só o próprio nível");
  assert.equal(lerFiltros({ nivel: ["meu"] }).meuNivel, false);
});

test("nível da licença", () => {
  assert.equal(lerNivel("internacional-c"), "internacional-c");
  assert.equal(lerNivel("Elite"), null);
  assert.equal(lerNivel(null), null);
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
  // Igual a condicao_publica (SQL): vazia cai para o início, sem maiúsculas.
  assert.equal(condicaoDaSessao({ condicao: "", inicio: "seco" }), "seco");
  assert.equal(condicaoDaSessao({ condicao: "Chuva-Fraca" }), "chuva-fraca");
  assert.equal(condicaoDaSessao(null), null);
  assert.equal(condicaoDaSessao([1]), null);
  assert.equal(tipoDaSessao("qualificacao"), "qualificacao");
  assert.equal(tipoDaSessao("sprint"), "corrida");
  assert.equal(tipoDaSessao("treino"), null);
  assert.equal(temperaturaDaSessao({ inicio: "seco", temperatura_pista: 38 }), 38);
  assert.equal(temperaturaDaSessao({ temperatura_pista: 38.5 }), null);
  assert.equal(temperaturaDaSessao({ temperatura_pista: 90 }), null);
  assert.equal(temperaturaDaSessao({ temperatura_pista: "38" }), null);
  assert.equal(temperaturaDaSessao(null), null);
  assert.equal(lerTemperatura(" 12 "), 12);
  assert.equal(lerTemperatura("-10"), -10);
  assert.equal(lerTemperatura("-11"), null);
  assert.equal(lerTemperatura("1e1"), null);
});

test("pedido de partilha validado", () => {
  const f = (o: Record<string, string>) => ({ get: (k: string) => o[k] ?? null });
  const sessao = "0F8FAD5B-D9CB-469F-A165-70867728950E";
  assert.deepEqual(lerPartilha(f({ sessao, volta: "3", condicao: "seco", tipo: "corrida" })),
    { sessao: sessao.toLowerCase(), volta: 3, condicao: "seco", tipo: "corrida", temperatura: null });
  assert.equal(lerPartilha(f({ sessao, volta: "3", condicao: "seco", tipo: "corrida", temperatura: "42" }))?.temperatura, 42);
  assert.equal(lerPartilha(f({ sessao, volta: "3", condicao: "seco", tipo: "corrida", temperatura: "  " }))?.temperatura, null);
  assert.equal(lerPartilha(f({ sessao, volta: "3", condicao: "seco", tipo: "corrida", temperatura: "80" })), null, "fora do intervalo");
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
    "Asa da frente: 30\nPneus: TE 22,5; TD 23\nx: ✓",
  );
  assert.equal(textoDoSetup(null, {}, ","), "");
  // Pressões gravadas com os ids das regras: nome e unidade, como as outras.
  assert.equal(
    textoDoSetup({ pressao_pneu_frente_esq: 23.5, pressao_pneu_x: 1 }, { pneus_psi: "Pressão dos pneus (PSI)", fe: "dianteiro esquerdo" }, ","),
    "Pressão dos pneus (PSI), dianteiro esquerdo: 23,5\npressao_pneu_x: 1",
  );
});
