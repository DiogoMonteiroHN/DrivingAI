import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { REGISTO_LINGUAS } from "../i18n/linguas.ts";
import { avisos, exigeProntidao, faltas, type Prontidao, type ProntidaoLingua } from "./prontidao-linguas.ts";

const aqui = path.dirname(fileURLToPath(import.meta.url));
const ficheiro = JSON.parse(readFileSync(path.join(aqui, "..", "i18n", "prontidao.json"), "utf8")) as Prontidao;

const pronta: ProntidaoLingua = {
  caminho: "fr",
  site: { faltam: 0 },
  legal: { existe: true },
  app: { faltam: 0 },
  motor: { faltam: 0 },
  voz: { gravadas: 10, total: 10, faltam: 0 },
  suspeitos: 0,
  pronta: true,
};
const com = (l: Partial<ProntidaoLingua>): Prontidao => ({ linguas: { "fr-FR": { ...pronta, ...l } } });

test("o ficheiro gerado tem todas as línguas do registo do site", () => {
  for (const l of REGISTO_LINGUAS) {
    assert.ok(Object.hasOwn(ficheiro.linguas, l.codigo), `${l.codigo} sem prontidão`);
    assert.equal(ficheiro.linguas[l.codigo].caminho, l.caminho);
  }
});

test("língua pronta e com voz da conversa: nada falta", () => {
  assert.deepEqual(faltas(com({}), "fr-FR", true), []);
});

test("cada falta aparece", () => {
  assert.equal(faltas(com({}), "fr-FR", false).length, 1);
  assert.match(faltas(com({ site: { faltam: 3 } }), "fr-FR", true)[0], /3 chaves em falta/);
  assert.match(faltas(com({ site: { faltam: 1 } }), "fr-FR", true)[0], /1 chave em falta/);
  assert.match(faltas(com({ legal: { existe: false } }), "fr-FR", true)[0], /páginas legais/);
  assert.match(faltas(com({ app: { faltam: 2 } }), "fr-FR", true)[0], /textos-app/);
  assert.match(faltas(com({ motor: { faltam: 2 } }), "fr-FR", true)[0], /textos-motor/);
  assert.match(faltas(com({ voz: { gravadas: 8, total: 10, faltam: 2 } }), "fr-FR", true)[0], /8 de 10/);
  assert.deepEqual(faltas(com({ suspeitos: 2 }), "fr-FR", true), [], "suspeitos não bloqueiam");
  assert.match(avisos(com({ suspeitos: 2 }), "fr-FR")[0], /2 pedaços suspeitos/);
  assert.deepEqual(avisos(com({ suspeitos: 0 }), "fr-FR"), []);
  assert.match(faltas(com({ suspeitos: null }), "fr-FR", true)[0], /não verificada/);
  assert.match(faltas(com({ caminho: null }), "fr-FR", true)[0], /registo do site/);
});

test("língua desconhecida nunca está pronta (nem com nomes do protótipo)", () => {
  assert.equal(faltas(com({}), "de-DE", true).length, 1);
  assert.equal(faltas(com({}), "constructor", true).length, 1);
});

test("só subir exige a língua pronta; descer ou ficar nunca", () => {
  assert.equal(exigeProntidao("beta", "em-preparacao"), true);
  assert.equal(exigeProntidao("ativa", "em-preparacao"), true);
  assert.equal(exigeProntidao("ativa", "beta"), true);
  assert.equal(exigeProntidao("beta", "ativa"), false);
  assert.equal(exigeProntidao("em-preparacao", "ativa"), false);
  assert.equal(exigeProntidao("ativa", "ativa"), false);
  // Estado atual desconhecido conta como em preparação (subir exige).
  assert.equal(exigeProntidao("beta", null), true);
  assert.equal(exigeProntidao("beta", "outro"), true);
  assert.equal(exigeProntidao("toString", "em-preparacao"), false);
});
