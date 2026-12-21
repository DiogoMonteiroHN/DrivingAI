import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { pistasF1 } from "./pistas.ts";
import { MOTIVOS, rotuloMotivos } from "./voltas-suspeitas.ts";

const MIGRACAO = readFileSync(
  new URL("../../../supabase/migrations/20261220040000_verificar_tempos.sql", import.meta.url),
  "utf8",
);

test("os motivos do site são os da base de dados", () => {
  const funcao = MIGRACAO.slice(MIGRACAO.indexOf("create function public.motivos_volta_suspeita"));
  const naBase = new Set([...funcao.slice(0, funcao.indexOf("$$;")).matchAll(/then '([a-z_]+)'/g)].map((m) => m[1]));
  naBase.add("abaixo_minimo");
  assert.ok(MIGRACAO.includes("array['abaixo_minimo']"));
  assert.deepEqual([...naBase].sort(), Object.keys(MOTIVOS).sort());
});

test("comprimentos para todas as pistas com nome, e só essas", () => {
  const naBase = [...MIGRACAO.matchAll(/\('f1-25', 'pista:(\d+)', (\d+),/g)].map((m) => [Number(m[1]), Number(m[2])]);
  assert.deepEqual(naBase.map(([id]) => id).sort((a, b) => a - b), pistasF1("en").map((p) => p.id).sort((a, b) => a - b));
  // Arredondados para baixo aos 100 m e dentro do que a tabela aceita.
  for (const [, m] of naBase) assert.ok(m % 100 === 0 && m >= 1000 && m <= 30000, String(m));
});

test("rótulos dos motivos", () => {
  assert.equal(rotuloMotivos([]), "");
  assert.equal(rotuloMotivos(null), "");
  assert.equal(rotuloMotivos(["setores", "velocidade"]), `${MOTIVOS.setores}; ${MOTIVOS.velocidade}`);
  assert.equal(rotuloMotivos(["<script>", 3, "toString"]), "motivo desconhecido; motivo desconhecido; motivo desconhecido");
});
