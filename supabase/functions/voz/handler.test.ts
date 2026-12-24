// node --experimental-strip-types --test supabase/functions/voz/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Deps, handle, limparTexto } from "./handler.ts";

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

test("os tempos vão por extenso para a ElevenLabs, e é isso que se paga e se guarda", async () => {
  const ditos: string[] = [];
  const pagos: number[] = [];
  const { d } = deps({
    sintetizar: async (_v, _m, texto) => {
      ditos.push(texto);
      return new Uint8Array([1, 0]);
    },
    gastar: async (_u, n) => {
      pagos.push(n);
      return "ok";
    },
  });
  const pedir = (texto: string) => handle({ texto, lingua: "pt-PT" }, cfg, d);
  assert.equal((await pedir("Fizeste 1:44,420, a 0,3 s da melhor.")).status, 200);
  assert.deepEqual(ditos, ["Fizeste um minuto e quarenta e quatro vírgula quatro, a três décimas da melhor."]);
  assert.deepEqual(pagos, [ditos[0].length]);
  // O mesmo tempo às décimas é o mesmo som: vem da cache.
  const r = await pedir("Fizeste 1:44,398, a 0,31 s da melhor.");
  assert.ok("som" in r && r.cache);
  // Um texto no limite passa, mesmo que por extenso fique maior: paga-se tudo, aos poucos de
  // cada vez que a base de dados aceita (1000).
  pagos.length = 0;
  assert.equal((await pedir("1:44,420 ".repeat(66).trim())).status, 200);
  assert.ok(ditos[1].length > 1000);
  assert.ok(pagos.every((n) => n > 0 && n <= 1000));
  assert.equal(pagos.reduce((a, b) => a + b, 0), ditos[1].length);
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
