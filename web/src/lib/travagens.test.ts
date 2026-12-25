/** Todos os números são sintéticos. */
import assert from "node:assert/strict";
import { test } from "node:test";
import * as debrief from "./debrief.ts";
import { comTravagemHabitual, semSaltos, separarTravagens, travagemDuvidosa } from "./travagens.ts";

const m = (curva: number, travagem_m: number | null, vmin_kmh: number | null = 120, aceleracao_m: number | null = 700) =>
  ({ curva, travagem_m, vmin_kmh, aceleracao_m });
/** Quatro voltas que travam para a curva 3 por volta dos 500 m e para a 5 por volta dos 1500 m. */
const outras = [498, 500, 502, 506].map((x) => [m(3, x), m(5, x + 1000, 90, 1650)]);

test("a regra é uma só: o debrief usa esta", () => {
  assert.equal(debrief.travagemDuvidosa, travagemDuvidosa);
});

test("travagem duvidosa: 100 m certos já contam, 99 não", () => {
  const iguais = [500, 500, 500].map((x) => m(3, x));
  assert.equal(travagemDuvidosa(m(3, 600), iguais), true);
  assert.equal(travagemDuvidosa(m(3, 400), iguais), true, "também para mais cedo");
  assert.equal(travagemDuvidosa(m(3, 599), iguais), false);
  assert.equal(travagemDuvidosa(m(3, Number.NaN), iguais), false);
});

test("separar: só sai a curva duvidosa, com o número dela", () => {
  const r = separarTravagens([m(5, 1503, 90, 1650), m(3, 640)], outras);
  assert.deepEqual(r.duvidosas, [3]);
  assert.deepEqual(r.certas.map((x) => x.curva), [5]);
  // Com o resto da curva também diferente, foi o piloto: a travagem mostra-se.
  assert.deepEqual(separarTravagens([m(3, 640, 150)], outras).duvidosas, []);
  // Sem voltas que cheguem para comparar, fica como está.
  assert.deepEqual(separarTravagens([m(3, 640)], outras.slice(0, 2)).duvidosas, []);
  assert.deepEqual(separarTravagens([], outras), { certas: [], duvidosas: [] });
});

test("travagem habitual: a duvidosa dá lugar à das outras voltas e o resto não muda", () => {
  const volta = [m(3, 640), m(5, 1503, 90, 1650)];
  assert.deepEqual(comTravagemHabitual(volta, outras), [m(3, 501), m(5, 1503, 90, 1650)]);
  assert.equal(volta[0].travagem_m, 640, "não mexe nas medidas de quem chama");
});

test("sem saltos: fica quem trava no sítio do costume, faça o que fizer o resto da curva", () => {
  const t = (xs: (number | null)[], salto = 100) => semSaltos(xs.map((x, i) => m(3, x, 100 + i * 20)), salto).map((x) => x.travagem_m);
  assert.deepEqual(t([500, 510, 640, 495, 399]), [500, 510, 495]);
  assert.deepEqual(t([500, 510, 540, 495, 461], 40), [500, 510, 495, 461], "o próprio limite já é um salto");
  assert.deepEqual(t([500, null, 510]), [500, null, 510], "sem travagem medida, as outras medidas servem");
  // Metade das voltas em cada travagem da chicane: fica um dos sítios, nunca os dois.
  assert.deepEqual(t([500, 640, 504, 644]), [500, 504]);
  assert.deepEqual(t([null, null]), [null, null]);
  assert.deepEqual(semSaltos([], 100), []);
});
