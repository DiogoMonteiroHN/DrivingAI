// node --experimental-strip-types --test web/src/lib/licenca.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import * as servidor from "../../../supabase/functions/_shared/licenca.ts";
import { faltaPara, NIVEIS, nivelValido, REQUISITOS } from "./licenca.ts";

test("a escada e os requisitos são os do servidor", () => {
  assert.deepEqual([...NIVEIS], [...servidor.NIVEIS]);
  assert.deepEqual(REQUISITOS, servidor.REQUISITOS);
});

test("o que falta para o nível seguinte é igual ao do servidor", () => {
  const casos = [
    { nivel: "kart", pontos: 10, seguranca: null, ritmo: null, consistencia: null, corridas_limpas: 0 },
    { nivel: "kart", pontos: 35, seguranca: 30, ritmo: 50, consistencia: 60, corridas_limpas: 1 },
    { nivel: "nacional", pontos: 100, seguranca: 60, ritmo: 70, consistencia: 70, corridas_limpas: 6 },
  ];
  for (const c of casos) {
    const s = servidor.falta({ pontos: c.pontos, seguranca: c.seguranca, corridas_limpas: c.corridas_limpas });
    // O servidor calcula o nível; aqui parte-se do nível guardado (o mesmo, nestes casos).
    assert.equal(servidor.nivel({ pontos: c.pontos, seguranca: c.seguranca, corridas_limpas: c.corridas_limpas }), c.nivel);
    assert.deepEqual(faltaPara(c), s);
  }
  assert.equal(faltaPara({ nivel: "elite", pontos: 900, seguranca: 95, ritmo: 90, consistencia: 90, corridas_limpas: 60 }), null);
  assert.equal(nivelValido("hacker"), "kart");
});
