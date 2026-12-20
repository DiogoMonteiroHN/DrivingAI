import { test } from "node:test";
import assert from "node:assert/strict";
import type { Amostra } from "./volta-ficheiro.ts";
import { alvos, consistencia, idealDeVoltas, medirEstilo, perfilEstilo, voltaAlvo } from "./estilo.ts";

/** 1000 m, uma curva com ápice em 450 m. `meio` = metros à velocidade mínima; `ataque` =
 *  metros até ao travão a fundo; `virar` = metros a travar com o volante virado. */
function volta(o: Partial<{ meio: number; ataque: number; rampa: number; virar: number }> = {}): Amostra[] {
  const meio = o.meio ?? 20;
  const s: Amostra[] = [];
  let t = 0;
  for (let d = 0; d <= 999; d++) {
    let kmh = 250, trav = 0, acel = 1, vol = 0;
    const fimMeio = 450 + meio;
    if (d >= 300 && d < 450) {
      kmh = 250 - (150 * (d - 300)) / 150;
      acel = 0;
      trav = Math.min(1, 0.1 + ((d - 300) / Math.max(1, o.ataque ?? 1)) * 0.9);
      if (d >= 450 - (o.virar ?? 0)) vol = 0.3;
    } else if (d >= 450 && d < fimMeio) {
      kmh = 100; acel = 0; vol = 0.3;
    } else if (d >= fimMeio && d < fimMeio + 200) {
      kmh = 100 + (150 * (d - fimMeio)) / 200;
      acel = Math.min(1, (d - fimMeio + 1) / Math.max(1, o.rampa ?? 1));
    }
    if (d > 0) t += (1 / (kmh / 3.6)) * 1000;
    s.push({ d, t: Math.round(t), kmh, acel, trav, vol, mudanca: 4 });
  }
  return s;
}
const troco = { curva: 1, w0: 250, w1: 800 };

test("mede ataque ao travão, travar a virar, meio da curva e acelerador", () => {
  const m = medirEstilo(volta({ meio: 100, ataque: 60, virar: 30, rampa: 80 }), troco);
  assert.ok(m);
  assert.ok((m.ataqueMs as number) > 300, `ataque ${m.ataqueMs}`);
  assert.equal(m.travarAVirarM, 30);
  assert.ok(m.meioM >= 100);
  assert.ok((m.aceleracaoMs as number) > 1000, `acel ${m.aceleracaoMs}`);
  const r = medirEstilo(volta({ meio: 10 }), troco);
  assert.ok(r);
  assert.ok((r.ataqueMs as number) < 50);
  assert.equal(r.travarAVirarM, 0);
  assert.ok(r.meioM <= 25, `meio ${r.meioM}`);
  // Fora da volta: não se mede.
  assert.equal(medirEstilo(volta().filter((a) => a.d < 500), troco), null);
});

test("perfil: precisa de 5 medidas por traço", () => {
  const u = medirEstilo(volta({ meio: 100, ataque: 60, virar: 30, rampa: 80 }), troco)!;
  const v = medirEstilo(volta({ meio: 10 }), troco)!;
  assert.equal(perfilEstilo([u, u], []).curvas.valor, null);
  const p = perfilEstilo([u, u, u, u, u], [90000, 90100, 90200]);
  assert.equal(p.curvas.valor, "u");
  assert.equal(p.travagem.valor, "progressiva");
  assert.equal(p.travarAVirar.valor, "muito");
  assert.equal(p.acelerador.valor, "suave");
  assert.equal(p.consistencia.desvioMs, 100);
  const q = perfilEstilo([v, v, v, v, v], []);
  assert.equal(q.curvas.valor, "v");
  assert.equal(q.travagem.valor, "agressiva");
  assert.equal(q.acelerador.valor, "rapido");
  assert.equal(q.consistencia.desvioMs, null);
});

test("consistência ignora piões e pede 3 voltas", () => {
  assert.deepEqual(consistencia([90000, 90000]), { desvioMs: null, voltas: 2 });
  assert.deepEqual(consistencia([90000, 90000, 90000, 150000]), { desvioMs: 0, voltas: 3 });
});

test("volta-alvo sobe com o nível e nunca passa a ideal", () => {
  assert.equal(voltaAlvo(90000, 89000, "kart"), 89600);
  assert.equal(voltaAlvo(90000, 89000, "elite"), 89000);
  assert.equal(voltaAlvo(90000, 89000, null), 89600);
  assert.equal(voltaAlvo(90000, 89000, "inventado"), 89600);
  assert.equal(voltaAlvo(90000, null, "elite"), 90000);
  assert.equal(voltaAlvo(90000, 91000, "elite"), 90000);
  assert.equal(voltaAlvo(null, 89000, "elite"), null);
});

test("volta ideal: melhores pedaços das voltas com a mesma divisão", () => {
  assert.equal(idealDeVoltas([[10, 20, 30], [12, 18, 31], null, [1, 1]]), 10 + 18 + 30);
  assert.equal(idealDeVoltas([null]), null);
});

test("alvos por pista, carro e condição (sem condição: fora)", () => {
  const a = alvos([
    { jogo: "f1-25", pista: "pista:5", carro: "f1", condicoes: { inicio: "seco" },
      laps: [{ tempo_ms: 90000, valida: true, microsetores_ms: [45000, 45000] }, { tempo_ms: 89000, valida: true, microsetores_ms: [44000, 45000] }] },
    { jogo: "f1-25", pista: "pista:5", carro: "f1", condicoes: { inicio: "seco" },
      laps: [{ tempo_ms: 89500, valida: true, microsetores_ms: [45000, 44500] }, { tempo_ms: 80000, valida: false, microsetores_ms: null }] },
    { jogo: "f1-25", pista: "pista:5", carro: "f1", condicoes: {}, laps: [{ tempo_ms: 70000, valida: true, microsetores_ms: null }] },
  ], "elite");
  assert.equal(a.length, 1);
  assert.equal(a[0].melhorMs, 89000);
  assert.equal(a[0].idealMs, 88500);
  assert.equal(a[0].alvoMs, 88500);
  assert.equal(a[0].voltas, 3);
});

test("travagem que vem de antes do troço: não mede ataque nem travar a virar", () => {
  const m = medirEstilo(volta({ ataque: 100 }), { curva: 1, w0: 395, w1: 800 });
  assert.ok(m);
  assert.equal(m.ataqueMs, null);
  assert.equal(m.travarAVirarM, null);
});

test("curva sem travagem (só levantar o pé) fica de fora", () => {
  const s = volta().map((a) => ({ ...a, trav: 0 }));
  assert.equal(medirEstilo(s, troco), null);
});

test("ideal mais lenta do que a melhor não se mostra", () => {
  const a = alvos([{ jogo: "f1-25", pista: "pista:5", carro: "f1", condicoes: { inicio: "seco" },
    laps: [{ tempo_ms: 89000, valida: true, microsetores_ms: null }, { tempo_ms: 90400, valida: true, microsetores_ms: [45000, 45400] }] }], "elite");
  assert.equal(a[0].idealMs, null);
  assert.equal(a[0].alvoMs, 89000);
});
