// node --experimental-strip-types --test supabase/functions/voz/para_voz.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { paraVoz } from "./para_voz.ts";

type Casos = Record<string, [string, string][]>;
const casos = JSON.parse(readFileSync(new URL("../../../docs/localizacao/tempos-ditos.json", import.meta.url), "utf8")) as {
  app_e_servidor: Casos;
  so_servidor: Casos;
};

test("tempos por extenso e às décimas nas 4 línguas (os casos da app e os do debrief)", () => {
  for (const grupo of [casos.app_e_servidor, casos.so_servidor]) {
    assert.deepEqual(Object.keys(grupo), ["pt-PT", "pt-BR", "es-ES", "en-GB"]);
    for (const [lingua, lista] of Object.entries(grupo)) {
      for (const [texto, dito] of lista) {
        assert.equal(paraVoz(texto, lingua), dito, `${lingua}: ${texto}`);
        assert.equal(paraVoz(dito, lingua), dito, `${lingua}: já por extenso`);
      }
    }
  }
});

test("nunca dez décimas nem sessenta segundos, e o arredondamento passa para o minuto", () => {
  for (const [lingua, dez, sessenta] of [["pt-PT", /vírgula dez/, /sessenta/], ["es-ES", /coma diez/, /sesenta/], ["en-GB", /point ten/, /sixty/]] as const) {
    for (let ms = 55_000; ms < 125_000; ms += 7) {
      const s = String(Math.floor((ms % 60_000) / 1000)).padStart(2, "0");
      const dito = paraVoz(`${Math.floor(ms / 60_000)}:${s}.${String(ms % 1000).padStart(3, "0")}`, lingua);
      assert.ok(!/\d/.test(dito) && !dez.test(dito) && !sessenta.test(dito), `${ms}: ${dito}`);
    }
  }
});

test("língua sem palavras aqui: o texto fica como está", () => {
  for (const l of ["fr-FR", "constructor", ""]) assert.equal(paraVoz("1:44,420 et 0,3 s", l), "1:44,420 et 0,3 s");
});
