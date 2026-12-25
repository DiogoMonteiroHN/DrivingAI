import assert from "node:assert/strict";
import { test } from "node:test";
import { completa, medirLado, semBuracos } from "./avancado.ts";
import type { RivalExtras } from "./extras-formato.ts";
import { amostrasDoRival, lerRival } from "./extras-rival.ts";

/** Um rival inventado: 200 m a 100 km/h, a travar dos 50 aos 100 m. */
function rival(mexer: Partial<RivalExtras> = {}): RivalExtras {
  const n = 41;
  const k = Array.from({ length: n }, (_, i) => i);
  return {
    carro: 6, volta: 3, daFrente: true, deTras: false, lider: false, maisRapida: false, anulada: false, boxes: false, tempoMs: 7200,
    t: k.map((i) => i * 180), kmh: k.map((i) => (i < 10 ? 100 : i < 20 ? 100 - (i - 10) * 4 : 60 + (i - 20) * 2)),
    acel: k.map((i) => (i < 10 || i >= 22 ? 1 : 0)), trav: k.map((i) => (i >= 10 && i < 20 ? 0.8 : 0)), mudanca: k.map((i) => (i < 12 ? 4 : 3)), ...mexer,
  };
}

test("o traçado de um rival lê-se como uma volta: numa curva lenta também se mede", () => {
  const s = amostrasDoRival(rival(), 5);
  assert.equal(s[0].d, 0);
  assert.equal(s[s.length - 1].d, 200);
  // Os pontos da app ficam tal e qual, e pelo meio nunca há mais de 100 ms.
  assert.deepEqual(s.find((x) => x.d === 55), { d: 55, t: 1980, kmh: 96, acel: 0, trav: 0.8, vol: 0, mudanca: 4 });
  assert.ok(s.every((x, i) => i === 0 || (x.t - s[i - 1].t <= 100 && x.d > s[i - 1].d && x.t > s[i - 1].t)));
  assert.ok(semBuracos(s, 0, 200) && completa(s, 200));
  const m = medirLado(s, { curva: 1, w0: 40, w1: 130 });
  assert.equal(m.pedal, "trava");
  assert.ok(m.travagemM !== null && Math.abs(m.travagemM - 50) <= 5, String(m.travagemM));
  assert.equal(m.vminKmh, 60);
  assert.equal(m.mudanca, 3);
});

test("onde falta uma coluna fica o buraco; um tempo que anda para trás não entra", () => {
  const base = rival();
  const s = amostrasDoRival({ ...base, trav: base.trav.map((v, i) => (i > 5 && i < 20 ? null : v)) }, 5);
  assert.equal(s.some((x) => x.d > 25 && x.d < 100), false);
  assert.equal(completa(s, 200), false);
  const torto = amostrasDoRival({ ...base, t: base.t.map((v, i) => (i === 7 ? 100 : v)) }, 5);
  assert.ok(torto.every((x, i) => i === 0 || x.t > torto[i - 1].t));
  assert.equal(torto.some((x) => x.d === 35), false);
  // Restrito: a app manda a coluna toda ausente. Não há traçado nenhum.
  assert.deepEqual(amostrasDoRival({ ...base, acel: base.acel.map(() => null) }, 5), []);
});

test("a referência de um rival no endereço", () => {
  assert.deepEqual(lerRival("6-12"), { carro: 6, volta: 12 });
  assert.deepEqual(lerRival("23-255"), { carro: 23, volta: 255 });
  for (const x of ["24-1", "6-256", "6", "-1-2", "6-12 ", "a-1", "", "006-1", "6-0001"]) assert.equal(lerRival(x), null, x);
});
