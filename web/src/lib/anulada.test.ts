import assert from "node:assert/strict";
import { test } from "node:test";
import { ondeAnulada, quilometros, textoAnulada, zonasDasCurvas } from "./anulada.ts";
import type { Mapa } from "./mapa.ts";

const c = (curva: number, travagem_m: number | null, aceleracao_m: number | null) => ({ curva, travagem_m, aceleracao_m });
const curva = (n: number) => ({ tipo: "curva", n });

// Curvas com os números da sessão, que não têm de ser seguidos (1, 4, 5, 9).
const voltas = [
  { corner_metrics: [c(1, 580, 780), c(4, 1800, 2030), c(5, 2160, 2340), c(9, 4000, 4200)] },
  { corner_metrics: [c(1, 590, 790), c(4, 1810, 2040), c(5, 2170, 2350), c(9, 4010, 4210)] },
  // Um pião na curva 5 não a muda de sítio.
  { corner_metrics: [c(1, 585, 785), c(5, 2100, 2990)] },
  { corner_metrics: null },
];

test("zonas: a mediana das voltas, com os números da sessão", () => {
  assert.deepEqual(zonasDasCurvas(voltas, null), [
    { n: 1, de: 585, ate: 785 }, { n: 4, de: 1805, ate: 2035 }, { n: 5, de: 2160, ate: 2350 }, { n: 9, de: 4005, ate: 4205 },
  ]);
  assert.deepEqual(zonasDasCurvas([{ corner_metrics: [c(1, null, 700), c(2, 900, 800), c(3, Number.NaN, 5)] }], null), []);
});

test("onde: dentro da curva, logo a seguir, ou só a distância", () => {
  const z = zonasDasCurvas(voltas, null);
  assert.deepEqual(ondeAnulada(700, z), curva(1));
  // Sair largo: 95 m depois da curva 4 ainda é dela, mesmo com a 5 já a 30 m.
  assert.deepEqual(ondeAnulada(2130, z), curva(4));
  assert.deepEqual(ondeAnulada(2170, z), curva(5));
  assert.deepEqual(ondeAnulada(4300, z), curva(9));
  assert.deepEqual(ondeAnulada(1770, z), curva(4));
  // A meio de uma reta não se escolhe uma curva à sorte.
  assert.deepEqual(ondeAnulada(1200, z), { tipo: "km", m: 1200 });
  assert.deepEqual(ondeAnulada(4400, z), { tipo: "km", m: 4400 });
  assert.deepEqual(ondeAnulada(1200, []), { tipo: "km", m: 1200 });
});

test("onde: já começou anulada e não se sabe são coisas diferentes", () => {
  const z = zonasDasCurvas(voltas, null);
  assert.deepEqual(ondeAnulada(0, z), { tipo: "inicio" });
  for (const m of [null, undefined, Number.NaN, -1, 40_000]) assert.equal(ondeAnulada(m, z), null);
});

test("onde: uma curva só com o vértice no mapa também conta", () => {
  // Reta de 3 km ao longo de x, um ponto a cada 10 m.
  const mapa: Mapa = {
    pts: Array.from({ length: 301 }, (_, i) => [i * 10, 0]),
    curvas: [[1, 685, 3], [2, 760, 0], [3, 2500, 0]],
  };
  const z = zonasDasCurvas(voltas.slice(0, 1).map(() => ({ corner_metrics: [c(1, 580, 780)] })), mapa);
  assert.deepEqual(z.map((x) => [x.n, x.vertice]), [[1, undefined], [2, 760], [3, 2500]]);
  // A 1 está medida (580 a 780); a 2, logo a seguir, só tem vértice (710 a 860).
  assert.deepEqual(ondeAnulada(650, z), curva(1));
  assert.deepEqual(ondeAnulada(770, z), curva(2));
  assert.deepEqual(ondeAnulada(850, z), curva(2));
  assert.deepEqual(ondeAnulada(2520, z), curva(3));
  assert.deepEqual(ondeAnulada(1700, z), { tipo: "km", m: 1700 });
});

test("onde, em texto: o mesmo na tabela das voltas e no modo avançado", () => {
  const t = { inicio: "Já começou anulada", curva: "Anulada na curva {n}", km: "Anulada aos {km} km" };
  assert.equal(textoAnulada({ tipo: "curva", n: 8 }, t, ","), "Anulada na curva 8");
  assert.equal(textoAnulada({ tipo: "km", m: 2310 }, t, "."), "Anulada aos 2.3 km");
  assert.equal(textoAnulada({ tipo: "inicio" }, t, ","), "Já começou anulada");
  assert.equal(textoAnulada(null, t, ","), null);
});

test("quilómetros com o separador da língua", () => {
  assert.equal(quilometros(2310.3, ","), "2,3");
  assert.equal(quilometros(2310.3, "."), "2.3");
  assert.equal(quilometros(101, ","), "0,1");
});
