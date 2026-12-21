import { test } from "node:test";
import assert from "node:assert/strict";
import { lerAvaliacao, lerAvaliacoesPublicas, lerEstadoSite, lerMinhaAvaliacao, lerResumoAvaliacoes } from "./avaliacao.ts";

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

test("avaliações no site", () => {
  const l = lerAvaliacoesPublicas([
    { nome_publico: "site_a", estrelas: 5, frase: "Ótimo", mes: "2026-12-01",
      melhoria: { jogo: "f1-25", pista: "pista:10", carro: "f1", condicao: "seco", antes_ms: 108000, agora_ms: 106800 } },
    { nome_publico: "site_b", estrelas: 2, frase: null, mes: "2026-11-01", melhoria: null },
    { nome_publico: "x", estrelas: 6, frase: null, mes: "2026-11-01", melhoria: null },
    { nome_publico: "y", estrelas: 3, frase: null, mes: "ontem", melhoria: null },
    null,
  ]);
  assert.equal(l.length, 2);
  assert.equal(l[0].melhoria?.agora_ms, 106800);
  assert.equal(l[1].frase, null);
  assert.deepEqual(lerAvaliacoesPublicas(null), []);
  assert.deepEqual(lerResumoAvaliacoes([{ total: 2, media: "3.0", publicadas: 1 }]), { total: 2, media: 3, publicadas: 1 });
  assert.deepEqual(lerResumoAvaliacoes([{ total: 0, media: null, publicadas: 0 }]), { total: 0, media: null, publicadas: 0 });
  assert.equal(lerResumoAvaliacoes([{ total: 1, media: 7, publicadas: 0 }]), null);
  assert.equal(lerResumoAvaliacoes([]), null);
  assert.equal(lerEstadoSite("por_rever"), "por_rever");
  assert.equal(lerEstadoSite("outro"), null);
});
