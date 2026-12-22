// node --experimental-strip-types --test supabase/functions/_shared/setups_regras.test.ts
// Os parâmetros que a base de dados usa para conferir os setups partilhados (migração
// 20261220017000) são os mesmos das regras de cada jogo (rules/games/*.yaml → regras_dados.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { REGRAS } from "./regras_dados.ts";

const MIGRACAO = new URL("../../migrations/20261220017000_setups_regras.sql", import.meta.url);

test("os parâmetros da base de dados são os do YAML de cada jogo", () => {
  const tudo = readFileSync(MIGRACAO, "utf8");
  // Só o insert dos parâmetros (até ao primeiro ";" depois dele).
  const i = tudo.indexOf("insert into public.regras_parametros");
  const sql = tudo.slice(i, tudo.indexOf(";", i));
  const vistos = new Map<string, string[]>();
  for (const [, jogo, parametro] of sql.matchAll(/\('([a-z0-9-]+)', '([a-z0-9_]+)'\)/g)) {
    vistos.set(jogo, [...(vistos.get(jogo) ?? []), parametro]);
  }
  assert.ok(vistos.size > 0, "a migração tem parâmetros");
  // Todos os jogos com parâmetros no YAML têm-nos na base de dados. Um jogo sem parâmetros (o LMU
  // não publica o setup) não tem linhas: os setups dele ficam "por verificar".
  for (const [jogo, j] of Object.entries(REGRAS.jogos)) {
    if (j.parametros.length > 0) assert.ok(vistos.has(jogo), `${jogo} falta em regras_parametros`);
    else assert.ok(!vistos.has(jogo), `${jogo} sem parâmetros no YAML mas com linhas na base de dados`);
  }
  for (const [jogo, ids] of vistos) {
    const yaml = REGRAS.jogos[jogo]?.parametros.map((p) => p.id);
    assert.ok(yaml, `${jogo} tem regras`);
    assert.deepEqual([...ids].sort(), [...yaml].sort(), jogo);
    // Limites medidos no YAML ainda não estão na base de dados: se aparecerem, levá-los também.
    const medidos = REGRAS.jogos[jogo].parametros.filter((p) => p.min !== undefined);
    assert.deepEqual(medidos, [], `${jogo}: há limites medidos no YAML por levar para regras_parametros`);
  }
});
