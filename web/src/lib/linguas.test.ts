import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { HTML_LANG, LOCALES, LOCALES_VISIVEIS, pickLocale } from "../i18n/config.ts";
import { REGISTO_LINGUAS } from "../i18n/linguas.ts";
import { combinar, lerLinhas } from "./linguas-estado.ts";
import { JA_EXISTEM, lerPedidoOuExiste } from "./linguas-pedidas.ts";

const aqui = path.dirname(fileURLToPath(import.meta.url));
const raiz = path.join(aqui, "..", "..", "..");

/** As linhas que a migração do 6.7 cria em public.linguas. */
function linhasDaMigracao(): { codigo: string; caminho: string; nome: string; estado: string }[] {
  const dir = path.join(raiz, "supabase", "migrations");
  const f = readdirSync(dir).find((n) => /^\d+_linguas\.sql$/.test(n));
  assert.ok(f, "migração das línguas não encontrada");
  const sql = readFileSync(path.join(dir, f), "utf8");
  const bloco = /insert into public\.linguas \(codigo, caminho, nome, estado\) values([\s\S]*?);/.exec(sql);
  assert.ok(bloco, "insert das línguas não encontrado");
  return [...bloco[1].matchAll(/\('([^']*)', '([^']*)', '([^']*)', '([^']*)'\)/g)].map((m) => ({
    codigo: m[1], caminho: m[2], nome: m[3], estado: m[4],
  }));
}

test("o registo do site é igual às línguas criadas na base de dados", () => {
  const site = REGISTO_LINGUAS.map(({ codigo, caminho, nome, estado }) => ({ codigo, caminho, nome, estado }));
  assert.deepEqual(site, linhasDaMigracao());
});

test("registo: códigos e caminhos válidos e únicos", () => {
  const codigos = REGISTO_LINGUAS.map((l) => l.codigo);
  const caminhos = REGISTO_LINGUAS.map((l) => l.caminho);
  assert.equal(new Set(codigos).size, codigos.length);
  assert.equal(new Set(caminhos).size, caminhos.length);
  for (const l of REGISTO_LINGUAS) {
    assert.match(l.codigo, /^[a-z]{2}-[A-Z]{2}$/);
    // Duas letras: o menu do painel troca a língua no caminho com /^\/[a-z]{2}/.
    assert.match(l.caminho, /^[a-z]{2}$/);
    assert.ok(Intl.supportedValuesOf("timeZone").includes(l.fuso) || l.fuso === "UTC", l.fuso);
    assert.ok(l.estiloEngenheiro.length > 20 && l.fraseAmostra.length > 10);
  }
  assert.ok(LOCALES.includes("pt"), "a língua por omissão tem de existir");
});

/** Todas as chaves (caminhos com pontos) de um dicionário. */
function chaves(o: unknown, prefixo = ""): string[] {
  if (!o || typeof o !== "object" || Array.isArray(o)) return [prefixo];
  return Object.entries(o).flatMap(([k, v]) => chaves(v, prefixo ? `${prefixo}.${k}` : k));
}

test("cada língua do registo tem dicionário com as mesmas chaves e páginas legais", () => {
  const dic = (c: string) => JSON.parse(readFileSync(path.join(aqui, "..", "i18n", "dictionaries", `${c}.json`), "utf8"));
  const base = chaves(dic("pt")).sort();
  for (const l of REGISTO_LINGUAS) {
    assert.deepEqual(chaves(dic(l.caminho)).sort(), base, `dicionário ${l.caminho}`);
    assert.ok(existsSync(path.join(aqui, "..", "legal", `${l.caminho}.ts`)), `páginas legais ${l.caminho}`);
  }
  // E nenhum dicionário a mais (uma língua esquecida fora do registo).
  const ficheiros = readdirSync(path.join(aqui, "..", "i18n", "dictionaries")).map((f) => f.replace(/\.json$/, ""));
  assert.deepEqual(ficheiros.sort(), [...LOCALES].sort());
});

test("config: as 4 de hoje, como antes", () => {
  assert.deepEqual([...LOCALES], ["pt", "br", "es", "en"]);
  assert.deepEqual(HTML_LANG, { pt: "pt-PT", br: "pt-BR", es: "es-ES", en: "en-GB" });
  assert.deepEqual([...LOCALES_VISIVEIS], ["pt", "br", "es", "en"]);
  assert.deepEqual([...JA_EXISTEM].sort(), ["en-GB", "es-ES", "pt-BR", "pt-PT"]);
});

test("língua pelo browser: o mesmo resultado de antes do 6.7", () => {
  const casos: [string | null, string][] = [
    [null, "pt"], ["", "pt"], ["pt-BR", "br"], ["pt-br,pt;q=0.8", "br"], ["pt", "pt"], ["pt-PT", "pt"],
    ["pt-AO", "pt"], ["pt-Latn-BR", "br"], ["es-MX", "es"], ["es", "es"], ["en-US,en;q=0.9", "en"],
    ["fr-FR,fr;q=0.9,en;q=0.8", "en"], ["de", "pt"], ["fr;q=0, es;q=0.5", "es"], ["en;q=0.1,pt-BR;q=0.9", "br"],
  ];
  for (const [h, esperado] of casos) assert.equal(pickLocale(h), esperado, String(h));
  // Uma língua escondida nunca é escolhida pelo browser.
  assert.equal(pickLocale("pt-BR", ["pt", "es", "en"]), "pt");
  assert.equal(pickLocale("es-ES", ["pt", "br", "en"]), "pt");
});

test("estado da base de dados: manda sobre o registo", () => {
  // Sem resposta: o registo (as 4 ativas).
  assert.deepEqual(combinar(null).visiveis, ["pt", "br", "es", "en"]);
  // Com resposta: as em beta ou ativas; uma sem linha ou em preparação fica escondida.
  const r = combinar([
    { codigo: "pt-PT", estado: "ativa" }, { codigo: "pt-BR", estado: "beta" },
    { codigo: "es-ES", estado: "em-preparacao" }, { codigo: "fr-FR", estado: "ativa" },
  ]);
  assert.deepEqual(r.visiveis, ["pt", "br"], "fr-FR sem dicionário nunca aparece; en-GB sem linha fica escondida");
  assert.deepEqual([...r.codigos].sort(), ["pt-BR", "pt-PT"]);
  // Os pedidos seguem o mesmo estado.
  assert.equal(lerPedidoOuExiste("es", "ES", "", r.codigos as ReadonlySet<string>) === "existe", false);
  assert.equal(lerPedidoOuExiste("pt", "BR", "", r.codigos as ReadonlySet<string>), "existe");
});

test("resposta da base de dados mal formada não se usa", () => {
  assert.equal(lerLinhas(null), null);
  assert.equal(lerLinhas({ codigo: "pt-PT" }), null);
  assert.equal(lerLinhas([{ codigo: "pt-PT" }]), null);
  assert.deepEqual(lerLinhas([{ codigo: "pt-PT", estado: "ativa", x: 1 }]), [{ codigo: "pt-PT", estado: "ativa" }]);
});
