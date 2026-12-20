import { test } from "node:test";
import assert from "node:assert/strict";
import { lerResultado, nomeParametro, valorSetup } from "./setup-ia.ts";

test("lerResultado: lê o que a função devolve e ignora o que está estragado", () => {
  const r = lerResultado({
    resumo: "Subviragem.",
    aceites: [
      { parametro: "asa_frente", de: 20, para: 22, motivo: "Mais apoio." },
      { parametro: "asa_tras", para: 18, motivo: "Sem de." },
      { parametro: "<script>", para: 1, motivo: "x" },
      { parametro: "camber_frente", para: "3", motivo: "x" },
      null,
    ],
    rejeitadas: [
      { parametro: "x", motivo: "bloqueado" }, { parametro: "y", motivo: "fora_dos_limites" },
      { parametro: "z", motivo: "a_mais" }, { parametro: "w", motivo: "repetido" }, null,
    ],
    avisos_regras: [{ codigo: "parc_ferme" }, { codigo: "regra_por_confirmar" }, { codigo: "regra_por_confirmar" }, 7],
    avisos: ["Poucas voltas.", 3],
    parc_ferme: true,
    sugeriveis: ["asa_frente", "asa_tras"],
    volta_do_setup: 4,
    contexto: { para: "corrida", lingua: "pt-PT" },
  });
  assert.deepEqual(r, {
    resumo: "Subviragem.",
    aceites: [
      { parametro: "asa_frente", de: 20, para: 22, motivo: "Mais apoio." },
      { parametro: "asa_tras", de: null, para: 18, motivo: "Sem de." },
    ],
    rejeitadas: 2,
    avisosRegras: ["parc_ferme", "regra_por_confirmar"],
    avisos: ["Poucas voltas."],
    parcFerme: true,
    sugeriveis: 2,
    voltaDoSetup: 4,
    para: "corrida",
  });
  assert.equal(lerResultado({ aceites: [], sugeriveis: [], contexto: { para: "final" } })?.para, null);
  assert.equal(lerResultado(null), null);
  assert.equal(lerResultado({ aceites: "x", sugeriveis: [] }), null);
  assert.equal(lerResultado({ aceites: [], sugeriveis: [] })?.sugeriveis, 0);
});

test("nomeParametro e valorSetup", () => {
  const nomes = { asa_frente: "Asa da frente", pneus_psi: "Pressão dos pneus (PSI)", fe: "dianteiro esquerdo" };
  assert.equal(nomeParametro("asa_frente", nomes), "Asa da frente");
  assert.equal(nomeParametro("pressao_pneu_frente_esq", nomes), "Pressão dos pneus (PSI), dianteiro esquerdo");
  assert.equal(nomeParametro("pressao_pneu_tras_dir", nomes), "pressao_pneu_tras_dir");
  assert.equal(nomeParametro("toString", nomes), "toString");
  assert.equal(valorSetup(22.5, ","), "22,5");
  assert.equal(valorSetup(0.1 + 0.2, "."), "0.3");
  assert.equal(valorSetup(null, ","), "—");
});
