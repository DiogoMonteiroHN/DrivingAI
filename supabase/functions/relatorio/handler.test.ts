// node --experimental-strip-types --test supabase/functions/relatorio/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Deps, type Guardar, handle, limpar, MAX_POR_DIA } from "./handler.ts";

const base = {
  pc_id: "0123456789abcdef0123456789abcdef",
  app_version: "0.1.0",
  os: "windows x86_64",
  kind: "erro",
  area: "voz",
  message: "pedaço de voz ilegível",
  log: [
    { at_ms: 1, level: "Info", area: "app", text: "arranque" },
    { at_ms: 2, level: "Error", area: "voz", text: "C:\\Users\\Diogo\\AppData\\x.ogg" },
  ],
};

function deps(hoje = 0) {
  const guardados: Guardar[] = [];
  const d: Deps = { enviadosHoje: async () => hoje, guardar: async (r) => void guardados.push(r) };
  return { d, guardados };
}

test("guarda um relatório anónimo, limpo de dados pessoais", async () => {
  const { d, guardados } = deps();
  const r = await handle(base, "u1", d);
  assert.equal(r.status, 201);
  assert.equal(guardados.length, 1);
  assert.equal(guardados[0].user_id, null, "erro automático não se liga à conta");
  assert.equal(guardados[0].relatorio.log[1].text, "C:\\Users\\…\\AppData\\x.ogg");
});

test("Reportar problema com sessão liga-se à conta", async () => {
  const { d, guardados } = deps();
  await handle({ ...base, kind: "reportado pelo piloto", description: "a voz cortou. ana@exemplo.pt" }, "u1", d);
  assert.equal(guardados[0].user_id, "u1");
  assert.equal(guardados[0].relatorio.description, "a voz cortou. …@…");
});

test("segunda barreira de privacidade", () => {
  assert.equal(limpar("mail joao.silva@gmail.com aqui"), "mail …@… aqui");
  assert.equal(limpar("/home/diogo/.config/x"), "/home/…/.config/x");
  assert.equal(limpar("/Users/ana/Library"), "/Users/…/Library");
  assert.equal(limpar("D:/Users/Rui/x"), "D:/Users/…/x");
  assert.equal(limpar("abrir \\\\PC-DO-RUI\\partilha"), "abrir \\\\…\\partilha");
  assert.equal(limpar("\\\\?\\C:\\jogo"), "\\\\?\\C:\\jogo", "caminho longo do Windows fica");
});

test("recusas e limites", async () => {
  const { d, guardados } = deps();
  assert.equal((await handle(null, null, d)).status, 400);
  assert.equal((await handle([], null, d)).status, 400);
  assert.equal((await handle({ ...base, pc_id: "abc" }, null, d)).status, 400);
  assert.equal((await handle({ ...base, app_version: "1.0<script>" }, null, d)).status, 400);
  assert.equal((await handle({ ...base, kind: "outro" }, null, d)).status, 400);
  assert.equal((await handle({ ...base, log: "x" }, null, d)).status, 400);
  assert.equal(guardados.length, 0);
  // Linhas estranhas saem; o resto fica cortado.
  const mau = { ...base, message: "x".repeat(10_000), log: [...base.log, { level: "Fatal", area: "a", text: "b" }, 42, null] };
  await handle(mau, null, d);
  assert.equal(guardados[0].relatorio.message.length, 1000);
  assert.equal(guardados[0].relatorio.log.length, 2);
  // Limite por PC por dia.
  const cheio = deps(MAX_POR_DIA);
  assert.equal((await handle(base, null, cheio.d)).status, 429);
  assert.equal(cheio.guardados.length, 0);
  // Muitas linhas: ficam as últimas.
  const muitas = deps();
  const log = Array.from({ length: 10_000 }, (_, i) => ({ at_ms: i, level: "Info", area: "a", text: String(i) }));
  await handle({ ...base, log }, null, muitas.d);
  assert.equal(muitas.guardados[0].relatorio.log.length, 3000);
  assert.equal(muitas.guardados[0].relatorio.log[2999].text, "9999");
});
