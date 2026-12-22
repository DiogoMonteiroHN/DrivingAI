import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { br } from "./br.ts";
import { en } from "./en.ts";
import { es } from "./es.ts";
import { pt } from "./pt.ts";
import { camposEmFalta, CAMPOS_EMPRESA, preencher, type TextosLegais } from "./tipos.ts";

const TODAS: Record<string, TextosLegais> = { pt, br, es, en };

test("preencher: dados da empresa ou marcador visível", () => {
  assert.equal(preencher("{EMPRESA}, NIF {NIF}. {EMAIL} / {EMAIL_PRIVACIDADE}", { EMPRESA: "X, Lda.", EMAIL: "a@b.pt" }, pt.marcadores),
    "X, Lda., NIF [NIF]. a@b.pt / [E-MAIL DE PRIVACIDADE]");
  assert.equal(preencher("{EMPRESA}", { EMPRESA: "   " }, pt.marcadores), "[NOME DA EMPRESA]");
  assert.deepEqual(camposEmFalta({ EMPRESA: "X", NIF: "" }), ["NIF", "MORADA", "TELEFONE", "EMAIL", "EMAIL_PRIVACIDADE", "RAL"]);
});

test("dicionários sem notas por resolver", () => {
  for (const l of Object.keys(TODAS)) {
    const tudo = readFileSync(new URL(`../i18n/dictionaries/${l}.json`, import.meta.url), "utf8");
    assert.doesNotMatch(tudo, /A CONFIRMAR|POR CONFIRMAR|TO BE CONFIRMED|\bTODO\b/, `por resolver em ${l}`);
  }
});

test("as 4 línguas têm as mesmas secções, sem campos desconhecidos", () => {
  // As mesmas secções em todas (o conteúdo de cada uma pode ter o que é próprio do país,
  // como os organismos de litígios de consumo).
  const forma = (t: TextosLegais) => (["termos", "privacidade", "cookies"] as const).map((k) => t[k].secoes.length);
  for (const [l, t] of Object.entries(TODAS)) {
    assert.deepEqual(forma(t), forma(pt), `estrutura de ${l}`);
    assert.deepEqual(Object.keys(t.marcadores).sort(), [...CAMPOS_EMPRESA].sort(), `marcadores de ${l}`);
    const tudo = JSON.stringify(t);
    for (const m of tudo.matchAll(/\{([A-Z_]+)\}/g)) {
      assert.ok([...CAMPOS_EMPRESA, "VERSAO"].includes(m[1]), `campo desconhecido {${m[1]}} em ${l}`);
    }
    // Publicado: sem notas por resolver nem avisos de rascunho.
    assert.doesNotMatch(tudo.replace(JSON.stringify(t.marcadores), ""), /\[[A-ZÁÉÍÓÚÇÃÕ]{2,}|[Rr]ascunho|[Bb]orrador|\b[Dd]raft\b/, `por resolver em ${l}`);
    // Nada do que não existe: palavra-passe/password só para dizer que não há.
    assert.doesNotMatch(tudo, /Google Analytics|Meta Pixel|DrivingAI/, `promessas antigas em ${l}`);
  }
});
