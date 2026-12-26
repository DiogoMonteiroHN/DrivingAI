/** Só para os testes: a corrida SINTÉTICA de Monza de `equipa-exemplo.json`, como a base de dados a
 *  devolve, e outra, também inventada, com os dados do carro. Nenhum valor é de um piloto. */
import { readFileSync } from "node:fs";
import type { LinhaCarro } from "./carro-factos.ts";
import type { SessaoDebrief } from "./debrief.ts";
import type { ConsumoFactos, LeiturasEquipa, SetupFactos } from "./equipa-factos.ts";
import { lerEquipa } from "./equipa-sessao.ts";
import type { CarroDaVolta } from "./extras-ecra.ts";
import type { ExtrasFicheiro } from "./extras-formato.ts";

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
export const leiturasMonza: LeiturasEquipa = { equipa: lerEquipa(x.equipa), resumo: x.resumo, consumo, setups, extras: false, asaFrente: null };

// ---- Uma corrida inventada com os dados do carro ---------------------------------------------

/** 14 voltas numa pista de 4800 m com quatro curvas, uma paragem no fim da 6 (de médios para duros). Sai
 *  com 24 kg no setup, gasta 1,2 por volta e acaba com 6,8. */
const [VOLTAS, PAROU_NA] = [14, 6];
const COMPRIMENTO_M = 4800;
const numeros = Array.from({ length: VOLTAS }, (_, i) => i + 1);
/** As voltas em que passa na meta com a bateria quase vazia. */
const VAZIAS = new Set([2, 3, 5, 9]);
const redondo = (x: number) => Math.round(x * 1000) / 1000;

export const linhasExemplo: LinhaCarro[] = numeros.map((n) => {
  const idade = n <= PAROU_NA ? n - 1 : n - PAROU_NA - 1;
  const comp = n <= PAROU_NA ? 17 : 18;
  // Atrás, à frente: a esquerda gasta-se mais dos dois lados.
  const desg = (voltas: number) => [2.4, 1.8, 2, 1.4].map((x) => redondo(x * voltas));
  const carro: CarroDaVolta = {
    boxes: n === PAROU_NA || n === PAROU_NA + 1,
    ini: { comp, idade, comb_kg: redondo(23.6 - 1.2 * (n - 1)), ers_mj: n === 1 ? 3.8 : VAZIAS.has(n - 1) ? 0.3 : 1.5, desg: desg(idade), asa_fe: 0, asa_fd: 0 },
    fim: { comp, idade, comb_kg: redondo(23.6 - 1.2 * n), ers_mj: n === VOLTAS ? 0.9 : VAZIAS.has(n) ? 0.3 : 1.5, desg: desg(idade + 1), asa_fe: 0, asa_fd: 0 },
    ers_gasto_mj: 5.2, ers_mguk_mj: 3.1, ers_mguh_mj: 1.9, pneu_max_c: [101, 96, 94, 93], travao_max_c: [640, 620, 900, 820],
  };
  return { numero: n, carro };
});

/** O ficheiro de uma volta: na reta entre as curvas 2 e 3 a bateria acaba antes da travagem, e nas voltas
 *  pares gasta lá mais. Traz um rival, que não é do piloto. */
export const ficheiroExemplo = (volta: number, tempoMs: number | null): ExtrasFicheiro => {
  const passoRapidoM = 5;
  const metros = Array.from({ length: COMPRIMENTO_M / passoRapidoM + 1 }, (_, k) => k * passoRapidoM);
  const gasta = volta % 2 ? 1300 : 1700;
  return {
    volta, tempoMs, comprimentoM: COMPRIMENTO_M, passoRapidoM, passoLentoM: 20,
    canais: {
      ers_kj: metros.map((m) => (m < 1700 ? 1900 : m < 3300 ? Math.max(0, 1600 - gasta * Math.min(1, (m - 1700) / 1300)) : 900 + (m - 3300) * 0.4)),
      mguk_kw: metros.map((m) => (m >= 1700 && m < 3000 ? 120 : 0)),
    },
    rivais: [{ carro: 7, volta, daFrente: true, deTras: false, lider: false, maisRapida: false, anulada: false, boxes: false, tempoMs: 77_777, t: [77_777], kmh: [333], acel: [1], trav: [0], mudanca: [8] }],
  };
};

/** Curva, travagem e pé a fundo. */
const CURVAS = [[1, 700, 900], [2, 1500, 1700], [3, 3300, 3500], [4, 3800, 4000]] as const;
/** Quão mal lhe corre a curva 2 em cada volta: perde 15 ms por ponto, vai mais devagar e acelera mais tarde.
 *  A 1, a 2 e a 8 são as voltas contra as quais a app mediu as seguintes. */
const MAL = [5, 0, 3, 6, 2, 4, 1, 0, 4, 2, 5, 3, 6, 1];
export const corridaExemplo: SessaoDebrief = {
  jogo: "f1-25", pista: "pista:11", carro: "f1", tipo_sessao: "corrida", created_at: "2026-01-11T12:00:00Z",
  condicoes: { inicio: "seco", curvas: "oficiais" },
  laps: numeros.map((n) => {
    const q = MAL[n - 1];
    const contra = MAL[n === 1 || n === 2 ? 0 : n <= 8 ? 1 : 7];
    const [s1, s2, s3] = [30_000 + (n === 1 ? 5_000 : n === PAROU_NA + 1 ? 17_000 : n > PAROU_NA ? 0 : 400), 31_000 + 10 * q, 29_500 + (n === PAROU_NA ? 6_000 : 0)];
    const micro = Array.from({ length: 24 }, (_, k) => (k >= 9 && k <= 15 && n % 2 === 0 ? 3_490 : 3_500));
    micro[0] += s1 + s2 + s3 - micro.reduce((a, b) => a + b, 0);
    return {
      numero: n, tempo_ms: s1 + s2 + s3, valida: true, s1_ms: s1, s2_ms: s2, s3_ms: s3, microsetores_ms: micro, mapa: null,
      corner_metrics: CURVAS.map(([curva, travagem_m, fundo]) => ({
        curva, travagem_m, vmin_kmh: curva === 2 ? 110 - q : 100, aceleracao_m: curva === 2 ? fundo + 2 * q : fundo,
        delta_ms: n === 1 ? null : curva === 2 ? 15 * (q - contra) : curva === 4 ? -40 : 0,
      })),
    };
  }),
};
const setupExemplo = { asa_frente: 31, asa_tras: 22, reparticao_travoes: 54, diferencial_acelerar: 45, combustivel: 24 };
export const leiturasExemplo: LeiturasEquipa = {
  // Com a equipa gravada e a meteorologia calada, sabe-se que não choveu.
  equipa: [{ id: "performance", observacoes: 1, ditas: 0, ultima: [], importante: [] }],
  resumo: { contactos: 4, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0, terminou: true },
  consumo: numeros.filter((n) => n !== PAROU_NA && n !== PAROU_NA + 1).map((numero) => ({ numero, combustivel_kg: 1.2, desgaste_pct: 2.4, composto: numero < PAROU_NA ? 17 : 18 })),
  setups: numeros.map((numero) => ({ numero, setup: setupExemplo })),
  extras: true, asaFrente: { danoPct: 0, ate: VOLTAS }, linhasCarro: linhasExemplo,
};
