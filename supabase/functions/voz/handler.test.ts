// node --experimental-strip-types --test supabase/functions/voz/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Deps, handle, limparTexto } from "./handler.ts";

const cfg = { modelo: "m", vozes: { "pt-PT": "voz-pt" } };

function deps(over: Partial<Deps> = {}) {
  const cache = new Map<string, Uint8Array>();
  const chamadas = { sint: 0, gastos: 0 };
  const d: Deps = {
    piloto: async () => "u1",
    pedir: async () => "ok",
    gastar: async () => {
      chamadas.gastos++;
      return "ok";
    },
    cacheLer: async (k) => cache.get(k) ?? null,
    cacheGuardar: async (k, s) => {
      cache.set(k, s);
    },
    sintetizar: async () => {
      chamadas.sint++;
      return new Uint8Array([1, 0, 2, 0]);
    },
    sha256: async (t) => `h${t.length}`,
    ...over,
  };
  return { d, cache, chamadas };
}

test("gera, guarda na cache e da segunda vez não paga", async () => {
  const { d, chamadas } = deps();
  const r1 = await handle({ texto: "Boa sessão.", lingua: "pt-PT" }, cfg, d);
  assert.equal(r1.status, 200);
  assert.ok("som" in r1 && !r1.cache);
  const r2 = await handle({ texto: "  Boa   sessão. ", lingua: "pt-PT" }, cfg, d);
  assert.ok("som" in r2 && r2.cache);
  assert.equal(chamadas.sint, 1);
  assert.equal(chamadas.gastos, 1);
});

test("recusa sem sessão, língua ou voz por configurar, texto mau e limites", async () => {
  assert.equal((await handle({ texto: "a", lingua: "pt-PT" }, cfg, deps({ piloto: async () => null }).d)).status, 401);
  assert.equal((await handle({ texto: "a", lingua: "fr-FR" }, cfg, deps().d)).status, 400);
  assert.equal((await handle({ texto: "a", lingua: "es-ES" }, cfg, deps().d)).status, 503);
  assert.equal((await handle({ texto: "", lingua: "pt-PT" }, cfg, deps().d)).status, 400);
  assert.equal((await handle({ texto: "x".repeat(601), lingua: "pt-PT" }, cfg, deps().d)).status, 400);
  assert.equal((await handle({ texto: 5, lingua: "pt-PT" }, cfg, deps().d)).status, 400);
  assert.equal((await handle(null, cfg, deps().d)).status, 400);
  assert.equal((await handle({ texto: "a", lingua: "pt-PT" }, cfg, deps({ pedir: async () => "limite" }).d)).status, 429);
  const gratis = deps({ pedir: async () => "plano" });
  assert.equal((await handle({ texto: "a", lingua: "pt-PT" }, cfg, gratis.d)).status, 403);
  assert.equal(gratis.chamadas.sint, 0, "plano grátis não gera");
  const g = deps({ gastar: async () => "limite" });
  assert.equal((await handle({ texto: "a", lingua: "pt-PT" }, cfg, g.d)).status, 429);
  assert.equal(g.chamadas.sint, 0, "não gera depois do limite");
});

test("som estranho da ElevenLabs não chega à app; cache que falha não estraga", async () => {
  const mau = deps({ sintetizar: async () => new Uint8Array([1, 2, 3]) });
  assert.equal((await handle({ texto: "a", lingua: "pt-PT" }, cfg, mau.d)).status, 502);
  const semCache = deps({ cacheGuardar: async () => Promise.reject(new Error("x")) });
  assert.equal((await handle({ texto: "a", lingua: "pt-PT" }, cfg, semCache.d)).status, 200);
});

test("texto: controlo e caracteres invisíveis recusados; espaços juntos", () => {
  assert.equal(limparTexto("a\u0000b"), null);
  assert.equal(limparTexto("a\u202eb"), null);
  assert.equal(limparTexto(" a \n b "), "a b");
});
