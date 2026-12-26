import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { REGISTO_LINGUAS } from "../i18n/linguas.ts";

const aqui = path.dirname(fileURLToPath(import.meta.url));
const ler = (f: string) => readFileSync(path.join(aqui, f), "utf8");

/** Os números desta frase, como se escrevem no ecrã. */
const NUMEROS: Record<string, string> = {
  três: "3", tres: "3", three: "3", quinze: "15", quince: "15", fifteen: "15",
};

/** O conselho de travagem do exemplo, com os textos gravados de uma língua: "Curva 3: trava 15
 *  metros mais tarde." */
function gravada(codigo: string): string {
  const f = JSON.parse(ler(`frases-voz/${codigo}.json`)) as Record<string, string>;
  return `${f["corner.3"].replace(/,$/, ":")} ${f["brake.later.15"]}`
    .replace(/\p{L}+/gu, (p) => NUMEROS[p] ?? p);
}

test("a frase de exemplo do site e do Super Admin é uma que o engenheiro diz mesmo", () => {
  const admin = ler("voz-admin.ts");
  for (const { caminho, codigo } of REGISTO_LINGUAS) {
    const frase = gravada(codigo);
    const { radio } = JSON.parse(ler(`../i18n/dictionaries/${caminho}.json`)).hero;
    assert.equal(radio.frase, frase, caminho);
    assert.ok(admin.includes(`"${codigo}": "${frase}",`), `${codigo}: ${frase}`);
  }
});
