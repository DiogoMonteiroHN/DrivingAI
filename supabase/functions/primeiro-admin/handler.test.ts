// node --experimental-strip-types --test supabase/functions/primeiro-admin/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { handle, iguais } from "./handler.ts";

const SEG = "abcdefghijklmnopqrstuvwxyz0123";
const deps = (o: Partial<{ aal: string; tent: boolean; criar: "ok" | "existe" | "perfil"; sem: boolean }> = {}) => {
  const c = { criou: 0, sessao: "" as string | null };
  return {
    c,
    d: {
      utilizador: async () => (o.sem ? null : { id: "u1", aal: o.aal ?? "aal2", sessao: "s1" }),
      tentativa: async () => o.tent ?? true,
      criar: async (_u: string, sessao: string | null) => {
        c.sessao = sessao;
        c.criou++;
        return o.criar ?? "ok";
      },
    },
  };
};

test("cria com sessão, 2FA e o código certo", async () => {
  const { d, c } = deps();
  assert.equal((await handle({ codigo: ` ${SEG} ` }, SEG, d)).status, 200);
  assert.equal(c.criou, 1);
  assert.equal(c.sessao, "s1");
});

test("sem segredo configurado a página não existe; recusas pela ordem certa", async () => {
  assert.equal((await handle({ codigo: SEG }, undefined, deps().d)).status, 404);
  assert.equal((await handle({ codigo: "curto" }, "curto", deps().d)).status, 404);
  assert.equal((await handle({ codigo: SEG }, SEG, deps({ sem: true }).d)).status, 401);
  assert.equal((await handle({ codigo: SEG }, SEG, deps({ aal: "aal1" }).d)).status, 403);
  assert.equal((await handle({ codigo: SEG }, SEG, deps({ tent: false }).d)).status, 429);
  const errado = deps();
  assert.equal((await handle({ codigo: SEG + "x" }, SEG, errado.d)).status, 403);
  assert.equal(errado.c.criou, 0, "código errado não cria");
  assert.equal((await handle({ codigo: SEG }, SEG, deps({ criar: "existe" }).d)).status, 409);
  const semPerfil = await handle({ codigo: SEG }, SEG, deps({ criar: "perfil" }).d);
  assert.equal(semPerfil.status, 409);
  assert.match(semPerfil.json.erro ?? "", /perfil/);
  assert.equal((await handle(null, SEG, deps().d)).status, 403);
});

test("comparação", () => {
  assert.ok(iguais("abc", "abc"));
  assert.ok(!iguais("abc", "abd"));
  assert.ok(!iguais("abc", "abcd"));
});
