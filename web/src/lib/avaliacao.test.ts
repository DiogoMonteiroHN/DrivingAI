import { test } from "node:test";
import assert from "node:assert/strict";
import { lerAvaliacao, lerMinhaAvaliacao } from "./avaliacao.ts";

test("formulário da avaliação", () => {
  assert.deepEqual(lerAvaliacao("4", "  Bom.  ", "1"), { estrelas: 4, frase: "Bom.", mostrar: true });
  assert.deepEqual(lerAvaliacao("1", "", null), { estrelas: 1, frase: null, mostrar: false });
  assert.equal(lerAvaliacao("0", "", null), null);
  assert.equal(lerAvaliacao("6", "", null), null);
  assert.equal(lerAvaliacao(null, "", null), null);
  assert.equal(lerAvaliacao("3", "a".repeat(501), null), null);
});

test("resposta do servidor", () => {
  const r = lerMinhaAvaliacao({
    pode: true, pedir: true,
    melhoria: { pista: "pista:10", carro: "f1", condicao: "seco", antes_ms: 108000, agora_ms: 106800 },
    avaliacao: null,
  });
  assert.equal(r?.melhoria?.antes_ms, 108000);
  // Uma "melhoria" que não melhora não se mostra.
  assert.equal(lerMinhaAvaliacao({ pode: true, pedir: false, melhoria: { pista: "p", carro: "f1", condicao: "seco", antes_ms: 1, agora_ms: 2 }, avaliacao: null })?.melhoria, null);
  assert.equal(lerMinhaAvaliacao(null), null);
  assert.equal(lerMinhaAvaliacao({ pedir: true }), null);
  assert.equal(lerMinhaAvaliacao({ pode: true, pedir: false, melhoria: null, avaliacao: { estrelas: 2, frase: null, mostrar_no_site: false } })?.avaliacao?.estrelas, 2);
});
