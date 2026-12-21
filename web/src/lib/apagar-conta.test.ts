import assert from "node:assert/strict";
import { test } from "node:test";
import { corpoJwt, erroApagar, SESSAO_RECENTE_MS, sessaoRecente } from "./apagar-conta.ts";

const AGORA = 1_800_000_000_000;

test("sessão recente: o método mais recente do amr, até 15 minutos", () => {
  assert.ok(sessaoRecente([{ method: "otp", timestamp: AGORA / 1000 - 60 }], AGORA));
  assert.ok(!sessaoRecente([{ method: "otp", timestamp: 1 }, { method: "totp", timestamp: AGORA / 1000 - 60 }], AGORA),
    "um 2FA inscrito agora numa sessão antiga não conta como entrada");
  assert.ok(sessaoRecente([{ method: "totp", timestamp: 1 }, { method: "magiclink", timestamp: AGORA / 1000 - 60 }], AGORA));
  assert.ok(!sessaoRecente([{ method: "otp", timestamp: (AGORA - SESSAO_RECENTE_MS) / 1000 - 1 }], AGORA));
  assert.ok(!sessaoRecente([{ method: "otp", timestamp: AGORA / 1000 + 3600 }], AGORA), "no futuro não conta");
  assert.ok(!sessaoRecente(undefined, AGORA));
  assert.ok(!sessaoRecente([], AGORA));
});

test("corpo do JWT (base64url) e lixo", () => {
  const corpo = Buffer.from(JSON.stringify({ sub: "u", amr: [{ method: "otp", timestamp: 5 }] })).toString("base64url");
  assert.deepEqual(corpoJwt(`a.${corpo}.b`).amr, [{ method: "otp", timestamp: 5 }]);
  assert.deepEqual(corpoJwt("lixo"), {});
  assert.deepEqual(corpoJwt(null), {});
});

test("erros da função → mensagens da página", () => {
  assert.equal(erroApagar({ status: 400, corpo: { erro: "confirmacao" } }), "confirmacao");
  assert.equal(erroApagar({ status: 403, corpo: { erro: "reentrar" } }), "reentrar");
  assert.equal(erroApagar({ status: 401, corpo: null }), "sessao");
  assert.equal(erroApagar({ status: 500, corpo: { erro: "<script>" } }), "falhou");
  assert.equal(erroApagar({ status: 503, corpo: null }), "falhou");
});
