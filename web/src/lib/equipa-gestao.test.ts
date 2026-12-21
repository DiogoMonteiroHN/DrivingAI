import assert from "node:assert/strict";
import { test } from "node:test";
import {
  erroEquipa, erroValido, impostosDoFormulario, linkConviteEquipa, lugaresDoFormulario, moedaDoFormulario, resultadoLugares,
  valorDoFormulario,
} from "./equipa-gestao.ts";

test("erros da base de dados", () => {
  assert.equal(erroEquipa({ code: "P0001", message: "cheia" }), "cheia");
  assert.equal(erroEquipa({ code: "P0001", message: "outra coisa" }), "falhou");
  assert.equal(erroEquipa({ code: "22023", message: "nome inválido" }), "nome");
  assert.equal(erroEquipa({ code: "42501", message: "plano" }), "falhou");
  assert.equal(erroEquipa(null), "falhou");
  assert.equal(erroValido("plano"), "plano");
  assert.equal(erroValido("<script>"), null);
});

test("link do convite", () => {
  assert.equal(linkConviteEquipa("https://lapsmate.com/x", "pt", "0123456789ab"), "https://lapsmate.com/pt/equipa/0123456789ab");
  assert.equal(linkConviteEquipa(undefined, "en", "0123456789ab"), "https://lapsmate.vercel.app/en/equipa/0123456789ab");
});

test("lugares: formulário e resposta da função", () => {
  assert.equal(lugaresDoFormulario("5"), 5);
  assert.equal(lugaresDoFormulario("3"), 3);
  assert.equal(lugaresDoFormulario("20"), 20);
  for (const v of ["2", "21", "5.5", "-4", "", "05x", null, 5]) assert.equal(lugaresDoFormulario(v), null, String(v));
  assert.equal(valorDoFormulario("500"), 500);
  assert.equal(valorDoFormulario("5,00"), null);
  assert.equal(valorDoFormulario(undefined), null);
  assert.equal(moedaDoFormulario("EUR"), "EUR");
  assert.equal(moedaDoFormulario("eur"), null);
  assert.equal(impostosDoFormulario("inclusive"), "inclusive");
  assert.equal(impostosDoFormulario("outro"), null);
  assert.deepEqual(resultadoLugares({ status: 200, corpo: { ok: true, mudou: true, pendente: false } }), { ok: "lugares" });
  assert.deepEqual(resultadoLugares({ status: 200, corpo: { ok: true, mudou: true, pendente: true } }), { ok: "lugaresPendente" });
  assert.deepEqual(resultadoLugares({ status: 200, corpo: { ok: true, mudou: false } }), { ok: "lugaresIgual" });
  assert.deepEqual(resultadoLugares({ status: 409, corpo: { ok: false, erro: "membros", membros: 4 } }), { erro: "lugaresMembros" });
  assert.deepEqual(resultadoLugares({ status: 409, corpo: { ok: false, erro: "sem_plano" } }), { erro: "plano" });
  assert.deepEqual(resultadoLugares({ status: 409, corpo: { ok: false, erro: "preco_mudou" } }), { erro: "lugaresPreco" });
  assert.deepEqual(resultadoLugares({ status: 503, corpo: null }), { erro: "falhou" });
  assert.deepEqual(resultadoLugares({ status: 400, corpo: { ok: false, erro: "__proto__" } }), { erro: "falhou" });
  // Todos os erros possíveis são válidos na página.
  for (const e of ["membros", "pagamento", "pendente", "cartao", "em_preparacao", "preco_mudou", "subscricao", "muitas", "em_curso", "em_teste"]) {
    const x = resultadoLugares({ status: 409, corpo: { erro: e } });
    assert.ok("erro" in x && erroValido(x.erro) === x.erro, e);
  }
});
