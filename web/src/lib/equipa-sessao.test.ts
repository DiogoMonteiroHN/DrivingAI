import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { ESPECIALISTAS, frase, lerEquipa } from "./equipa-sessao.ts";

const aqui = path.dirname(fileURLToPath(import.meta.url));
const linha = (o: Record<string, unknown> = {}) => ({ id: "spotter", observacoes: 4, ditas: 3, ultima: ["spot.clear"], importante: [], ...o });

test("lê o resumo e põe os especialistas pela ordem do painel", () => {
  const r = lerEquipa({ especialistas: [linha({ id: "sistemas" }), linha(), linha({ id: "performance", ditas: 0 })] });
  assert.deepEqual(r?.map((l) => l.id), ["performance", "spotter", "sistemas"]);
  assert.equal(r?.[1].observacoes, 4);
});

test("recusa resumos estranhos (as mesmas regras da base de dados)", () => {
  for (const mau of [
    null, [], "x", {}, { especialistas: [] },
    { especialistas: [linha({ id: "engenheiro" })] },
    { especialistas: [linha(), linha()] },
    { especialistas: [linha({ ditas: 5 })] },
    { especialistas: [linha({ observacoes: 1.5 })] },
    { especialistas: [linha({ observacoes: -1, ditas: 0 })] },
    { especialistas: [linha({ observacoes: 100_001 })] },
    { especialistas: [linha({ ultima: ["../x"] })] },
    { especialistas: [linha({ ultima: Array(13).fill("spot.clear") })] },
    { especialistas: [{ ...linha(), extra: 1 }] },
    { especialistas: [{ id: "spotter", observacoes: 1, ditas: 0, ultima: [] }] },
    { especialistas: Array(10).fill(0).map((_, i) => linha({ id: ESPECIALISTAS[i % 9] })) },
  ]) {
    assert.equal(lerEquipa(mau), null, JSON.stringify(mau));
  }
});

test("a frase junta os pedaços e não mostra meia frase", () => {
  const f = { "corner.1": "Curva um,", "x.y": "trava mais tarde." };
  assert.equal(frase(["corner.1", "x.y"], f), "Curva um, trava mais tarde.");
  assert.equal(frase(["x.y"], f), "Trava mais tarde.");
  assert.equal(frase([], f), null);
  assert.equal(frase(["corner.1", "nao.existe"], f), null);
  assert.equal(frase(["constructor"], f), null);
});

test("as frases do site estão iguais aos catálogos de voz (correr scripts/voz/frases_web.py)", () => {
  const cat = path.join(aqui, "../../../agent/voice/catalog");
  const yamls = readdirSync(cat).filter((f) => f.endsWith(".yaml"));
  assert.ok(yamls.length >= 4);
  const re = /^ {2}- \{id: ([a-z0-9._]+), tipo: [a-z]+, texto: "(.*)"\}$/;
  for (const y of yamls) {
    const esperado: Record<string, string> = {};
    for (const l of readFileSync(path.join(cat, y), "utf8").split("\n")) {
      const m = re.exec(l);
      if (m) esperado[m[1]] = m[2];
    }
    const gerado = JSON.parse(readFileSync(path.join(aqui, "frases-voz", y.replace(".yaml", ".json")), "utf8"));
    assert.deepEqual(gerado, esperado, y);
  }
});

test("o carregador conhece todas as línguas com catálogo", () => {
  const src = readFileSync(path.join(aqui, "frases-voz.ts"), "utf8");
  for (const f of readdirSync(path.join(aqui, "frases-voz"))) {
    assert.ok(src.includes(`"${f.replace(".json", "")}": () => import("./frases-voz/${f}")`), f);
  }
});
