import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import type { Amostra } from "./volta-ficheiro.ts";
import { alvos, consistencia, idealDeVoltas, lerParecidos, medidasEstilo, medirEstilo, perfilEstilo, pneusEstilo, quarto, sessoesDoPerfil, temposConsistencia, voltaAlvo } from "./estilo.ts";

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

/** Uma chicane sintética com duas travagens a virar: aos 500 m (30 m com o volante virado) e aos
 *  650 m (48 m). O ponto mais lento é aos 700 m e o acelerador vai a fundo aos 722. */
function chicane(): Amostra[] {
  let t = 0;
  return Array.from({ length: 1000 }, (_, d) => {
    const [a, b] = [d >= 500 && d < 540, d >= 650 && d < 700];
    const kmh = d < 500 ? 250 : d < 540 ? 250 - (d - 500) * 2 : d < 650 ? 170 + (d - 540) / 5 : d < 700 ? 192 - (d - 650) * 2 : d < 722 ? 92 : Math.min(250, 92 + (d - 722));
    if (d > 0) t += (1 / (kmh / 3.6)) * 1000;
    const trav = a || b ? 0.8 : 0;
    return { d, t: Math.round(t), kmh, acel: trav || (d >= 700 && d < 722) ? 0 : 1, trav, vol: (d >= 510 && d < 540) || (d >= 652 && d < 722) ? 0.3 : 0, mudanca: 4 };
  });
}

test("a melhor volta com a travagem mal medida mede-se na curva toda (dados sintéticos)", () => {
  const medida = (travagem_m: number) => [{ curva: 1, travagem_m, vmin_kmh: 92, aceleracao_m: 722 }];
  const virar = (proprias: ReturnType<typeof medida>, outras: ReturnType<typeof medida>[]) =>
    medidasEstilo(chicane(), 1000, { proprias, outras }).map((m) => m.travarAVirarM);
  const outras = [medida(498), medida(500), medida(502)];
  assert.deepEqual(virar(medida(500), []), [78], "bem medida");
  assert.deepEqual(virar(medida(650), []), [48], "sem outras voltas, não há como saber");
  assert.deepEqual(virar(medida(650), outras), [78]);
  // A volta de referência não tem medidas: servem as das outras da sessão.
  assert.deepEqual(virar([], outras), [78]);
  // Sem medidas nenhumas, as curvas procuram-se na própria volta (aqui, as duas da chicane).
  assert.equal(virar([], []).length, 2);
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

test("pneus e combustível: última sessão contra as anteriores, por pista e composto", () => {
  const vc = (kg: number | null, pct: number | null, composto: number | null = 17) => ({ combustivel_kg: kg, desgaste_pct: pct, composto });
  const s = (created_at: string, laps: ReturnType<typeof vc>[], pista = "pista:10", jogo = "f1-25", carro = "f1") => ({ created_at, jogo, pista, carro, laps });
  const linhas = pneusEstilo([
    s("2026-12-18T10:00:00Z", [vc(1.7, 2.2), vc(1.6, 2.0), vc(1.8, 2.4)]),
    s("2026-12-20T10:00:00Z", [vc(1.5, 1.8), vc(1.6, 1.6), vc(1.4, 1.7), vc(null, 1.9), vc(1.5, null, 16)]),
    s("2026-12-19T10:00:00Z", [vc(1.9, 2.6)]),
    // Outra pista com 2 voltas só: não chega.
    s("2026-12-21T10:00:00Z", [vc(1.5, 1.5), vc(1.5, 1.5)], "pista:3"),
    // A mesma pista e composto com um F2: outra linha, sem entrar no "antes" do F1.
    s("2026-12-17T10:00:00Z", [vc(1.0, 3.0), vc(1.0, 3.0), vc(1.0, 3.0)], "pista:10", "f1-25", "f2"),
  ]);
  assert.deepEqual(linhas.map((x) => x.carro), ["f1", "f2"]);
  assert.equal(linhas[1].combustivel, 1);
  assert.equal(linhas[1].combustivelAntes, null);
  const l = linhas[0];
  assert.equal(l.quando, "2026-12-20T10:00:00Z");
  assert.equal(l.voltas, 4);
  // Última: desgaste 1,6 1,7 1,8 1,9 → 1,75; combustível 1,4 1,5 1,6 → 1,5.
  assert.ok(Math.abs(l.desgaste! - 1.75) < 1e-9 && Math.abs(l.combustivel! - 1.5) < 1e-9, JSON.stringify(l));
  // Antes (18 e 19/12): desgaste 2,0 2,2 2,4 2,6 → 2,3; combustível 1,6 1,7 1,8 1,9 → 1,75.
  assert.ok(Math.abs(l.desgasteAntes! - 2.3) < 1e-9 && Math.abs(l.combustivelAntes! - 1.75) < 1e-9, JSON.stringify(l));
});

test("pneus e combustível: valores estranhos e composto desconhecido não contam", () => {
  const s = (laps: { combustivel_kg: number | null; desgaste_pct: number | null; composto: number | null }[]) =>
    ({ created_at: "2026-12-20T10:00:00Z", jogo: "f1-25", pista: "pista:10", carro: "f1", laps });
  assert.deepEqual(pneusEstilo([s([
    { combustivel_kg: 50, desgaste_pct: 1, composto: null },
    { combustivel_kg: Number.NaN, desgaste_pct: -1, composto: 17 },
    { combustivel_kg: 1, desgaste_pct: 1, composto: 1.5 },
  ])]), []);
  // Sem nada de antes: só a última.
  const l = pneusEstilo([s([1, 2, 3].map(() => ({ combustivel_kg: 1.5, desgaste_pct: null, composto: 18 })))]);
  assert.equal(l[0].combustivel, 1.5);
  assert.equal(l[0].desgaste, null);
  assert.equal(l[0].combustivelAntes, null);
});

test("pneus e combustível: uma sessão curta não esconde as anteriores; zeros e contrarrelógio não contam", () => {
  const vc = (kg: number | null, pct: number | null) => ({ combustivel_kg: kg, desgaste_pct: pct, composto: 17 });
  const s = (created_at: string, laps: ReturnType<typeof vc>[], tipo_sessao = "treino") =>
    ({ created_at, jogo: "f1-25", pista: "pista:10", carro: "f1", tipo_sessao, laps });
  const dez = Array.from({ length: 10 }, () => vc(1.6, 2.0));
  // 20/12 com 2 voltas; 18/12 com 10: a "última" é a de 18/12.
  const l = pneusEstilo([s("2026-12-20T10:00:00Z", [vc(1.5, 1.5), vc(1.5, 1.5)]), s("2026-12-18T10:00:00Z", dez)]);
  assert.equal(l.length, 1);
  assert.equal(l[0].quando, "2026-12-18T10:00:00Z");
  assert.equal(l[0].voltas, 10);
  assert.equal(l[0].desgasteAntes, null);
  // Zeros (desgaste desligado, depósito parado) e contrarrelógio: nada.
  assert.deepEqual(pneusEstilo([s("2026-12-20T10:00:00Z", [vc(0, 0), vc(0, 0), vc(0, 0)])]), []);
  assert.deepEqual(pneusEstilo([s("2026-12-20T10:00:00Z", dez, "contra-relogio")]), []);
});

test("pilotos parecidos: só agregados completos de 20 ou mais; linhas estranhas saem", () => {
  const base = { jogo: "f1-25", pista: "pista:10", condicao: "seco", nivel: "nacional", minha_melhor_ms: 90010 };
  const l = lerParecidos([
    { ...base, pilotos: 20, mediana_ms: 90011, p25_ms: 90006, p75_ms: 90015 },
    { ...base, pista: "pista:3", pilotos: null, mediana_ms: null, p25_ms: null, p75_ms: null },
    // 19 pilotos (não devia vir) ou um agregado em falta: sem agregados.
    { ...base, pista: "pista:4", pilotos: 19, mediana_ms: 90011, p25_ms: 90006, p75_ms: 90015 },
    { ...base, pista: "pista:5", pilotos: 25, mediana_ms: null, p25_ms: 90006, p75_ms: 90015 },
    { ...base, minha_melhor_ms: -1 }, null, "x", { ...base, nivel: "" },
  ]);
  assert.equal(l.length, 4);
  assert.deepEqual(l[0], { jogo: "f1-25", pista: "pista:10", carro: null, condicao: "seco", nivel: "nacional", minhaMelhorMs: 90010,
    pilotos: 20, medianaMs: 90011, p25Ms: 90006, p75Ms: 90015 });
  for (const x of l.slice(1)) assert.ok(x.pilotos === null && x.medianaMs === null && x.p25Ms === null, JSON.stringify(x));
  // Com a migração 20261220056000 cada linha diz o carro: F1 e F2 ficam em linhas diferentes.
  assert.deepEqual(lerParecidos([{ ...base, carro: "f1" }, { ...base, carro: "f2" }]).map((x) => x.carro), ["f1", "f2"]);
  // Quartis fora de ordem: sem grupo.
  assert.equal(lerParecidos([{ ...base, pilotos: 30, mediana_ms: 90000, p25_ms: 90010, p75_ms: 90020 }])[0].medianaMs, null);
  // O quarto: 90 010 entre q1 90 006 e a mediana 90 011 → 2.º quarto.
  assert.equal(quarto(l[0]), 2);
  assert.equal(quarto({ ...l[0], minhaMelhorMs: 90006 }), 1);
  assert.equal(quarto({ ...l[0], minhaMelhorMs: 90015 }), 3);
  assert.equal(quarto({ ...l[0], minhaMelhorMs: 90016 }), 4);
  assert.equal(quarto(l[1]), null);
  assert.deepEqual(lerParecidos(null), []);
});

test("o perfil do F1 25 não junta a F2 com o F1", () => {
  const s = [{ carro: "f2", n: 1 }, { carro: "f1", n: 2 }, { carro: "f2", n: 3 }];
  assert.deepEqual(sessoesDoPerfil("f1-25", s).map((x) => x.n), [1, 3], "só o carro da mais recente");
  assert.deepEqual(sessoesDoPerfil("iracing", s).map((x) => x.n), [1, 2, 3], "os outros jogos como antes");
  assert.deepEqual(sessoesDoPerfil("f1-25", []), []);
});

test("a consistência é do mesmo jogo e carro do perfil", () => {
  const sessao = (jogo: string, carro: string, ...tempos: number[]) =>
    ({ jogo, carro, laps: tempos.map((tempo_ms) => ({ valida: true, tempo_ms })) });
  const f2 = sessao("f1-25", "f2", 100000, 100100, 100200);
  const f1 = sessao("f1-25", "f1", 90000, 90500, 91000);
  const poucas = sessao("f1-25", "f1", 89000);
  const gt3 = sessao("iracing", "gt3", 80000, 80010, 80020);
  // O perfil é do F1: a F2 e o outro jogo, mais recentes, não contam.
  assert.deepEqual(temposConsistencia("f1-25", "f1", [poucas, gt3, f2, f1]), [90000, 90500, 91000]);
  assert.deepEqual(temposConsistencia("f1-25", "f2", [f1, f2]), [100000, 100100, 100200]);
  assert.deepEqual(temposConsistencia("f1-25", "f1", [poucas, f2]), [], "antes ficar sem valor do que usar outro carro");
  assert.deepEqual(temposConsistencia("f1-25", null, [f2, f1]), [100000, 100100, 100200], "sem perfil");
  assert.deepEqual(temposConsistencia("iracing", "outro", [f1, gt3]), [80000, 80010, 80020], "os outros jogos juntam os carros");
  assert.deepEqual(temposConsistencia(null, null, []), []);
  // Uma volta que não conta não faz a terceira.
  const anulada = { ...f1, laps: f1.laps.map((l, i) => ({ ...l, valida: i > 0 })) };
  assert.deepEqual(temposConsistencia("f1-25", "f1", [anulada, f1]), [90000, 90500, 91000]);
});

test("os pneus da F2 têm nome nas 4 línguas (senão o consumo medido não aparecia)", () => {
  for (const l of ["pt", "br", "es", "en"]) {
    const d = JSON.parse(readFileSync(new URL(`../i18n/dictionaries/${l}.json`, import.meta.url), "utf8"));
    // Compostos visuais da F2 na especificação da EA: 15 chuva, 19 supermacio, 20 a 22.
    for (const c of ["7", "8", "15", "16", "17", "18", "19", "20", "21", "22"]) {
      assert.ok(d.conta.estilo.compostos[c], `${l}: composto ${c}`);
    }
  }
});
