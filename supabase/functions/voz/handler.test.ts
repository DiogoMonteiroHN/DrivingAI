// node --experimental-strip-types --test supabase/functions/voz/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Deps, handle, limparTexto, MAX_CHARS, MAX_FALADO } from "./handler.ts";

const cfg = { modelo: "m", vozes: { "pt-PT": "voz-pt" }, linguas: ["pt-PT", "pt-BR", "es-ES", "en-GB"] };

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

// Passo 6.7: as línguas vêm do registo (public.linguas), não de uma lista no código.
test("línguas do registo: em preparação recusada, nova ativa aceite, sem registo vale a voz", async () => {
  const comFr = { modelo: "m", vozes: { "pt-PT": "voz-pt", "fr-FR": "voz-fr" }, linguas: ["pt-PT"] };
  assert.equal((await handle({ texto: "a", lingua: "fr-FR" }, comFr, deps().d)).status, 400, "fr-FR em preparação");
  const frAtiva = { ...comFr, linguas: ["pt-PT", "fr-FR"] };
  assert.equal((await handle({ texto: "a", lingua: "fr-FR" }, frAtiva, deps().d)).status, 200);
  const semRegisto = { ...comFr, linguas: null };
  assert.equal((await handle({ texto: "a", lingua: "fr-FR" }, semRegisto, deps().d)).status, 200);
  assert.equal((await handle({ texto: "a", lingua: "it-IT" }, semRegisto, deps().d)).status, 503);
  for (const l of ["pt", "__proto__", "constructor", "PT-PT", 3]) {
    assert.equal((await handle({ texto: "a", lingua: l }, semRegisto, deps().d)).status, 400, String(l));
  }
});

// A voz baralha os algarismos (medido): o que se sintetiza, conta e guarda é o texto por palavras.
test("números por palavras: é o que vai para a voz, o que se conta e a chave da cache", async () => {
  const texto = "Na curva 6 perdes +0,370 s.";
  const falado = "Na curva seis perdes mais trezentas e setenta milésimas.";
  const sint: string[] = [];
  const gastos: number[] = [];
  const { d, cache } = deps({
    sha256: async (t) => t,
    gastar: async (_u, n) => {
      gastos.push(n);
      return "ok";
    },
    sintetizar: async (_v, _m, t) => {
      sint.push(t);
      return new Uint8Array([1, 0]);
    },
  });
  // O som mau de antes, guardado com os algarismos: não volta a sair.
  cache.set(`pt-PT/voz-pt|m|pcm_24000|${texto}.pcm`, new Uint8Array([9, 9]));
  const r = await handle({ texto, lingua: "pt-PT" }, cfg, d);
  assert.ok("som" in r && !r.cache && r.som[0] === 1);
  assert.deepEqual(sint, [falado]);
  assert.deepEqual(gastos, [falado.length]);
  assert.ok(cache.has(`pt-PT/voz-pt|m|pcm_24000|${falado}.pcm`));
  const outra = await handle({ texto, lingua: "pt-PT" }, cfg, d);
  assert.ok("som" in outra && outra.cache);
  assert.equal(sint.length, 1);
});

test("sem números, a chave da cache é a de sempre (não se volta a pagar)", async () => {
  const { d, cache, chamadas } = deps({ sha256: async (t) => t });
  cache.set("pt-PT/voz-pt|m|pcm_24000|Boa sessão.pcm", new Uint8Array([7, 0]));
  const r = await handle({ texto: "Boa sessão", lingua: "pt-PT" }, cfg, d);
  assert.ok("som" in r && r.cache);
  assert.equal(chamadas.sint, 0);
});

test("limites: 600 no texto recebido; o falado cresce, mas nunca passa do que gastar_voz aceita", async () => {
  let falado = "";
  const { d } = deps({
    sintetizar: async (_v, _m, t) => {
      falado = t;
      return new Uint8Array([1, 0]);
    },
  });
  const denso = "Volta 7: 1:44,373. ".repeat(40).slice(0, MAX_CHARS - 1) + ".";
  assert.equal(denso.length, MAX_CHARS);
  assert.equal((await handle({ texto: denso, lingua: "pt-PT" }, cfg, d)).status, 200);
  assert.ok(falado.length > MAX_CHARS && falado.length <= MAX_FALADO, String(falado.length));
  assert.equal(MAX_FALADO, 1000, "public.gastar_voz recusa mais do que 1000 por pedido");
  assert.equal((await handle({ texto: denso + "1", lingua: "pt-PT" }, cfg, d)).status, 400);
});
