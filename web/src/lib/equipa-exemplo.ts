/** Só para os testes: a corrida SINTÉTICA de Monza de `equipa-exemplo.json`, como a base de dados a
 *  devolve. Nenhum valor é de um piloto. */
import { readFileSync } from "node:fs";
import type { SessaoDebrief } from "./debrief.ts";
import type { ConsumoFactos, LeiturasEquipa, SetupFactos } from "./equipa-factos.ts";
import { lerEquipa } from "./equipa-sessao.ts";

const x = JSON.parse(readFileSync(new URL("./equipa-exemplo.json", import.meta.url), "utf8")) as {
  sessao: Omit<SessaoDebrief, "created_at" | "laps">;
  voltas: (number | null)[][]; curvas: Record<string, (number | null)[][]>;
  setup: Record<string, unknown>; mexidas: Record<string, Record<string, number>>;
  resumo: NonNullable<LeiturasEquipa["resumo"]>; equipa: unknown;
};
export const frases = (codigo: string) =>
  JSON.parse(readFileSync(new URL(`./frases-voz/${codigo}.json`, import.meta.url), "utf8")) as Record<string, string>;
export const dicionario = (caminho: string) =>
  JSON.parse(readFileSync(new URL(`../i18n/dictionaries/${caminho}.json`, import.meta.url), "utf8"));

export const monza: SessaoDebrief = {
  ...x.sessao,
  created_at: "2026-01-10T12:00:00Z",
  laps: x.voltas.map(([numero, tempo_ms, s1_ms, s2_ms, s3_ms]) => ({
    numero: numero!, tempo_ms, valida: true, s1_ms, s2_ms, s3_ms, microsetores_ms: null, mapa: null,
    corner_metrics: x.curvas[String(numero)].map(([curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms]) =>
      ({ curva: curva!, travagem_m, vmin_kmh, aceleracao_m, delta_ms })),
  })),
};
const consumo: ConsumoFactos[] = x.voltas.filter((v) => v[5] !== null || v[6] !== null)
  .map((v) => ({ numero: v[0]!, combustivel_kg: v[5], desgaste_pct: v[6], composto: v[7] }));
let setup = x.setup;
const setups: SetupFactos[] = monza.laps.map(({ numero }) => {
  setup = { ...setup, ...x.mexidas[String(numero)] };
  return { numero, setup };
});
export const equipaCrua = x.equipa;
export const leiturasMonza: LeiturasEquipa = { equipa: lerEquipa(x.equipa), resumo: x.resumo, consumo, setups, extras: false, danoAsaPct: null };
