// node --experimental-strip-types --test supabase/functions/relatorio/handler.test.ts
// (Os limites por PC/IP/global são atómicos na base de dados: ver supabase/tests/80_relatorios.sql.)
import { test } from "node:test";
import assert from "node:assert/strict";
import { type Deps, type Guardar, handle, limpar } from "./handler.ts";

const PC = "0123456789abcdef0123456789abcdef";
const base = {
  pc_id: PC,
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

function deps(opts: { limite?: boolean; piloto?: string | null } = {}) {
  const guardados: Guardar[] = [];
  let perguntas = 0;
  const d: Deps = {
    guardar: async (r) => {
      if (opts.limite) return "limite";
      guardados.push(r);
      return "ok";
    },
    piloto: async () => {
      perguntas++;
      return opts.piloto ?? null;
    },
    idAleatorio: () => "f".repeat(32),
  };
  return { d, guardados, perguntas: () => perguntas };
}

test("guarda um relatório anónimo, limpo de dados pessoais, sem perguntar quem é", async () => {
  const x = deps({ piloto: "u1" });
  const r = await handle(base, x.d);
  assert.equal(r.status, 201);
  assert.equal(x.guardados.length, 1);
  assert.equal(x.guardados[0].user_id, null, "erro automático não se liga à conta");
  assert.equal(x.guardados[0].device_id, PC);
  assert.equal(x.guardados[0].limite_pc, PC);
  assert.equal(x.perguntas(), 0, "erro automático não gasta uma ida ao Auth");
  assert.equal(x.guardados[0].relatorio.log[1].text, "C:\\Users\\…\\AppData\\x.ogg");
});

test("Reportar problema com sessão liga-se à conta, sem o id do PC", async () => {
  const x = deps({ piloto: "u1" });
  await handle({ ...base, kind: "reportado pelo piloto", description: "a voz cortou. ana@exemplo.pt" }, x.d);
  assert.equal(x.guardados[0].user_id, "u1");
  assert.equal(x.guardados[0].device_id, "f".repeat(32), "o PC não fica ligado à conta");
  assert.equal(x.guardados[0].limite_pc, PC, "o limite continua a contar o PC");
  assert.equal(x.guardados[0].relatorio.description, "a voz cortou. …@…");
});

test("Reportar problema sem sessão fica anónimo", async () => {
  const x = deps({ piloto: null });
  await handle({ ...base, kind: "reportado pelo piloto" }, x.d);
  assert.equal(x.guardados[0].user_id, null);
  assert.equal(x.guardados[0].device_id, PC);
});

test("segunda barreira de privacidade", () => {
  assert.equal(limpar("mail joao.silva@gmail.com aqui"), "mail …@… aqui");
  assert.equal(limpar("/home/diogo/.config/x"), "/home/…/.config/x");
  assert.equal(limpar("/Users/ana/Library"), "/Users/…/Library");
  assert.equal(limpar("D:/Users/Rui/x"), "D:/Users/…/x");
  assert.equal(limpar("abrir \\\\PC-DO-RUI\\partilha"), "abrir \\\\…\\partilha");
  assert.equal(limpar("\\\\?\\C:\\jogo"), "\\\\?\\C:\\jogo", "caminho longo do Windows fica");
  // Casos encontrados na revisão.
  assert.equal(limpar("C:\\Users\\Diogo Silva\\AppData\\x"), "C:\\Users\\…\\AppData\\x");
  assert.equal(limpar("C:\\Users\\Ana Maria Sousa Lima\\AppData\\x"), "C:\\Users\\…\\AppData\\x", "4 palavras");
  assert.equal(limpar("C:\\Users\\Diogo e voz em D:\\x"), "C:\\Users\\… e voz em D:\\x", "frase solta: só a 1.ª palavra");
  assert.equal(limpar("/mnt/c/users/diogo/x"), "/mnt/c/users/…/x");
  assert.equal(limpar("\\\\SRV\\c$\\Users\\diogo\\x").includes("diogo"), false);
  assert.equal(limpar("\\\\SRV\\c$\\Users\\diogo\\x").includes("SRV"), false);
  assert.equal(limpar("\\\\?\\UNC\\SERVIDOR\\share\\x"), "\\\\?\\UNC\\…\\share\\x");
  assert.equal(limpar("path=\\\\SERVIDOR\\share"), "path=\\\\…\\share");
  assert.equal(limpar('"C:\\\\Users\\\\diogo\\\\voz"'), '"C:\\\\Users\\\\…\\\\voz"', "barras duplicadas");
  assert.equal(limpar("ligado a 85.240.1.2."), "ligado a …ip….");
});

test("IPs públicos saem; os da rede de casa e versões ficam", () => {
  assert.equal(limpar("ligado a 85.240.1.2:20777"), "ligado a …ip…:20777");
  assert.equal(limpar("ouvir 192.168.1.20:20777"), "ouvir 192.168.1.20:20777");
  assert.equal(limpar("ouvir 127.0.0.1"), "ouvir 127.0.0.1");
  assert.equal(limpar("Windows 10.0.26100.1"), "Windows 10.0.26100.1");
  assert.equal(limpar("v6 2001:db8:85a3::8a2e:370:7334 fim"), "v6 …ip… fim");
  assert.equal(limpar("v6 2001:0db8:0000:0000:0000:ff00:0042:8329"), "v6 …ip…");
  assert.equal(limpar("local fe80::1 fim"), "local fe80::1 fim");
  assert.equal(limpar("volta 1:23.456 às 12:30:45"), "volta 1:23.456 às 12:30:45");
});

test("cortar nunca deixa metades de emoji; surrogates soltos saem", async () => {
  const x = deps();
  await handle({ ...base, message: "a" + "😀".repeat(600) }, x.d);
  assert.ok(x.guardados[0].relatorio.message.isWellFormed());
  await handle({ ...base, message: "x\ud83dy\udc00z" }, x.d);
  assert.equal(x.guardados[1].relatorio.message, "xyz");
});

test("um campo enorme corta-se antes da limpeza (tempo limitado)", async () => {
  const x = deps();
  const t = performance.now();
  await handle({ ...base, message: "a".repeat(300_000), description: "b@".repeat(150_000) }, x.d);
  assert.ok(performance.now() - t < 200, `demorou ${Math.round(performance.now() - t)} ms`);
});

test("recusas e limites", async () => {
  const x = deps();
  assert.equal((await handle(null, x.d)).status, 400);
  assert.equal((await handle([], x.d)).status, 400);
  assert.equal((await handle({ ...base, pc_id: "abc" }, x.d)).status, 400);
  assert.equal((await handle({ ...base, app_version: "1.0<script>" }, x.d)).status, 400);
  assert.equal((await handle({ ...base, kind: "outro" }, x.d)).status, 400);
  assert.equal((await handle({ ...base, log: "x" }, x.d)).status, 400);
  assert.equal(x.guardados.length, 0);
  // Linhas estranhas saem; o resto fica cortado.
  const mau = { ...base, message: "x".repeat(10_000), log: [...base.log, { level: "Fatal", area: "a", text: "b" }, 42, null] };
  await handle(mau, x.d);
  assert.equal(x.guardados[0].relatorio.message.length, 1000);
  assert.equal(x.guardados[0].relatorio.log.length, 2);
  // Limite passado (decidido pela base de dados).
  const cheio = deps({ limite: true });
  assert.equal((await handle(base, cheio.d)).status, 429);
  // Muitas linhas: ficam as últimas.
  const muitas = deps();
  const log = Array.from({ length: 10_000 }, (_, i) => ({ at_ms: i, level: "Info", area: "a", text: String(i) }));
  await handle({ ...base, log }, muitas.d);
  assert.equal(muitas.guardados[0].relatorio.log.length, 3000);
  assert.equal(muitas.guardados[0].relatorio.log[2999].text, "9999");
});
