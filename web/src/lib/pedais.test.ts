import { test } from "node:test";
import assert from "node:assert/strict";
import type { Amostra } from "./volta-ficheiro.ts";
import { analisarPedais, correcoesVolante, retas, rolarAntesDoApice, solavancos, travagens } from "./pedais.ts";

type Op = Partial<{ travMax: number; pump: boolean; rola: number; meio: [number, number]; serra: boolean }>;

/** 1000 m, uma curva: trava de 300 a 450 m, ápice em 450 m, acelera a partir de 500 m. */
function volta(o: Op = {}): Amostra[] {
  const s: Amostra[] = [];
  let t = 0;
  const fimTrav = 450 - (o.rola ?? 0);
  for (let d = 0; d <= 999; d++) {
    let kmh = 250, trav = 0, acel = 1, vol = 0;
    if (d >= 300 && d < 450) {
      kmh = 250 - (150 * (d - 300)) / 150;
      acel = 0;
      trav = d < fimTrav ? (o.travMax ?? 1) : 0;
      if (o.pump && d >= 360 && d < 380) trav = 0.5;
    } else if (d >= 450 && d < 500) {
      kmh = 100; acel = 0.4;
    } else if (d >= 500 && d < 700) {
      kmh = 100 + (150 * (d - 500)) / 200;
    }
    if (d >= 420 && d < 520) vol = 0.4;
    if (o.serra && d >= 430 && d < 500) vol = d % 20 < 10 ? 0.4 : 0.25;
    if (o.meio && d >= o.meio[0] && d < o.meio[1]) acel = 0.6;
    if (d > 0) t += (1 / (kmh / 3.6)) * 1000;
    s.push({ d, t: Math.round(t), kmh, acel, trav, vol, mudanca: 4 });
  }
  return s;
}
const curvas = [{ curva: 6, w0: 250, w1: 600 }];

test("encontra as travagens e o máximo do travão", () => {
  const t = travagens(volta({ travMax: 0.8 }));
  assert.equal(t.length, 1);
  assert.equal(t[0].inicioM, 300);
  assert.equal(t[0].maxTravao, 0.8);
  assert.ok(t[0].perdaKmh >= 140);
});

test("solavancos: desce e volta a subir 15 pontos", () => {
  assert.equal(solavancos([0.2, 1, 1, 0.5, 1, 1, 0.3]), 1);
  assert.equal(solavancos([0.2, 1, 0.9, 0.95, 0.9, 1]), 0);
  assert.equal(solavancos([1, 0.4, 0.9, 0.3, 0.8]), 2);
});

test("largar o travão e voltar a travar sem acelerar é a mesma travagem (com solavanco)", () => {
  const s = volta();
  for (const a of s) if (a.d >= 360 && a.d < 375) a.trav = 0;
  const t = travagens(s);
  assert.equal(t.length, 1);
  assert.equal(t[0].solavancos, 1);
});

test("rolar sem pedais antes do ápice (em tempo)", () => {
  assert.equal(rolarAntesDoApice(volta(), 250, 600), 0);
  const r = rolarAntesDoApice(volta({ rola: 40 }), 250, 600) as number;
  assert.ok(r > 600 && r < 1500, `rolar ${r}`);
  assert.equal(rolarAntesDoApice(volta(), 600, 900), null);
});

test("retas e acelerador a meio (só a direito, depressa e 150 m seguidos)", () => {
  assert.deepEqual(retas(volta()).map((r) => r.meio), [false, false]);
  assert.equal(retas(volta({ meio: [50, 250] }))[0].meio, true);
  assert.equal(retas(volta({ meio: [50, 150] }))[0].meio, false);
});

test("correções de volante (mudar de lado numa chicane não conta)", () => {
  assert.equal(correcoesVolante(volta(), 250, 600), 0);
  assert.ok((correcoesVolante(volta({ serra: true }), 250, 600) as number) >= 2);
  const chicane = volta();
  for (const a of chicane) if (a.d >= 430 && a.d < 500) a.vol = a.d < 450 ? 0.4 : a.d < 475 ? -0.4 : 0.4;
  assert.equal(correcoesVolante(chicane, 250, 600), 0);
});

test("análise: limpo dá 'bem'; problemas na maioria das voltas dão 'atencao'", () => {
  const limpo = analisarPedais([volta()], curvas);
  assert.equal(limpo.travaoFundo.estado, "bem");
  assert.equal(limpo.solavancos.estado, "bem");
  assert.equal(limpo.largarCedo.estado, "bem");
  assert.equal(limpo.acelMeio.estado, "bem");
  assert.equal(limpo.volante.estado, "bem");
  const mau = () => volta({ travMax: 0.85, pump: true, rola: 40, meio: [50, 250], serra: true });
  const a = analisarPedais([mau(), mau(), mau()], curvas);
  assert.equal(a.travaoFundo.estado, "atencao");
  assert.equal(a.travaoFundo.maxMediano, 85);
  assert.equal(a.solavancos.estado, "atencao");
  assert.deepEqual(a.solavancos.curvas, [6]);
  assert.equal(a.largarCedo.curvas[0].curva, 6);
  assert.equal(a.acelMeio.trocos.length, 1);
  assert.equal(a.volante.curvas[0].curva, 6);
  // Só numa de três voltas: não chega.
  const b = analisarPedais([mau(), volta(), volta()], curvas);
  assert.equal(b.solavancos.estado, "bem");
  assert.equal(b.largarCedo.estado, "bem");
  assert.equal(b.acelMeio.estado, "bem");
  assert.equal(b.volante.estado, "bem");
  assert.equal(b.travaoFundo.estado, "bem");
  // Poucas travagens a fundo, mas algumas: só informação.
  assert.equal(analisarPedais([mau(), mau(), volta()], curvas).travaoFundo.estado, "info");
  // À chuva não se avalia o acelerador.
  assert.equal(analisarPedais([mau()], curvas, true).acelMeio.estado, "semDados");
});

test("sem voltas: sem dados (nunca 'bem')", () => {
  const a = analisarPedais([], curvas);
  for (const k of ["travaoFundo", "solavancos", "largarCedo", "acelMeio", "volante"] as const) assert.equal(a[k].estado, "semDados");
});
