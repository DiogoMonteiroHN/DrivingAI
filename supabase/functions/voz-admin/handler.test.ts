// node --experimental-strip-types --test supabase/functions/voz-admin/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { handle, vozesDe } from "./handler.ts";

const deps = (admin = true) => ({
  superAdmin: async () => admin,
  listar: async () => [{ id: "AbCdEfGh12345678", nome: "Voz", etiquetas: "pt" }],
  amostra: async () => new Uint8Array([1, 2]),
});

test("só o Super Admin", async () => {
  assert.equal((await handle({ acao: "vozes" }, deps(false))).status, 404);
  const r = await handle({ acao: "vozes" }, deps());
  assert.equal(r.status, 200);
});

test("amostra: voz e texto validados", async () => {
  assert.equal((await handle({ acao: "amostra", voz: "x/../y", texto: "olá" }, deps())).status, 400);
  assert.equal((await handle({ acao: "amostra", voz: "AbCdEfGh12345678", texto: "" }, deps())).status, 400);
  assert.equal((await handle({ acao: "amostra", voz: "AbCdEfGh12345678", texto: "x".repeat(301) }, deps())).status, 400);
  const r = await handle({ acao: "amostra", voz: "AbCdEfGh12345678", texto: "Curva 3: trava nos 100." }, deps());
  assert.ok("som" in r);
  assert.equal((await handle({ acao: "outra" }, deps())).status, 400);
});

test("vozes: só os campos que interessam, ids válidos", () => {
  const v = vozesDe({
    voices: [
      { voice_id: "AbCdEfGh12345678", name: "Engenheiro", labels: { accent: "portuguese", age: "middle aged" }, secret: "x" },
      { voice_id: "../mau", name: "x" },
    ],
  });
  assert.deepEqual(v, [{ id: "AbCdEfGh12345678", nome: "Engenheiro", etiquetas: "portuguese, middle aged" }]);
  assert.deepEqual(vozesDe(null), []);
});
