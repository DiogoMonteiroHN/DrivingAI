// node --experimental-strip-types --test web/src/lib/pista-real.test.ts
// Formas sintéticas (não são pistas reais): servem só para testar as contas.
import { test } from "node:test";
import assert from "node:assert/strict";
import { alinhar, aplicar, emPreparacao, numeracaoReal, projetar, reamostrar, realNoJogo, tracadoDaPista, tracadoValido, zonasTravagem, type TracadoReal } from "./pista-real.ts";

type P = [number, number];

// Uma "pista" assimétrica de ~3 km (sem simetrias que confundam o alinhamento).
const forma = (n: number): P[] =>
  Array.from({ length: n }, (_, i) => {
    const t = (2 * Math.PI * i) / n;
    const r = 400 + 120 * Math.cos(2 * t) + 60 * Math.sin(3 * t + 0.4);
    return [r * Math.cos(t) * 1.4, r * Math.sin(t)];
  });

/** Metros (x leste, z sul) → graus, à volta de um centro (o inverso de `projetar`). */
const paraGraus = (pts: P[], lon0 = 7.4, lat0 = 45.2): P[] => {
  const k = (Math.PI / 180) * 6_371_008.8;
  const c = Math.cos((lat0 * Math.PI) / 180);
  return pts.map((p) => [lon0 + p[0] / (k * c), lat0 - p[1] / k]);
};

const tracado = (lonlat: P[], curvas: [number, number, number][] = []): TracadoReal => ({
  jogo: "f1-25", pista: 99, nome: "Sintética", osm: { tipo: "way", ids: [1] }, extraido_em: "2026-12-20", lonlat, curvas,
});

test("regras do traçado real", () => {
  const ll = paraGraus(forma(50));
  assert.ok(tracadoValido(tracado(ll)));
  assert.ok(!tracadoValido(null));
  assert.ok(!tracadoValido({ ...tracado(ll), lonlat: ll.slice(0, 9) }));
  assert.ok(!tracadoValido({ ...tracado(ll), lonlat: [...ll, [200, 0]] }));
  assert.ok(!tracadoValido({ ...tracado(ll), lonlat: [...ll, [7.4, Number.NaN]] }));
  assert.ok(!tracadoValido({ ...tracado(ll), osm: { tipo: "node", ids: [1] } }));
  assert.ok(!tracadoValido({ ...tracado(ll), osm: { tipo: "way", ids: [] } }));
  assert.ok(!tracadoValido({ ...tracado(ll), extraido_em: "ontem" }));
  assert.ok(!tracadoValido({ ...tracado(ll), curvas: [[1, 7.4, 45.2], [1, 7.4, 45.2]] }));
  assert.ok(!tracadoValido({ ...tracado(ll), curvas: [[0, 7.4, 45.2]] }));
  // Um ponto a 100 km do resto: não é uma pista.
  assert.ok(!tracadoValido({ ...tracado(ll), lonlat: [...ll, [8.7, 45.2]] }));
});

test("tracadoDaPista só devolve traçados válidos do jogo e da pista pedidos", () => {
  const ll = paraGraus(forma(50));
  const f = { licenca: "ODbL-1.0", atribuicao: "", fonte: "", pistas: [{ ...tracado(ll), pista: 5 }, { pista: 7 }] };
  assert.equal(tracadoDaPista(f, "f1-25", 5)?.pista, 5);
  assert.equal(tracadoDaPista(f, "f1-25", 7), null);
  assert.equal(tracadoDaPista(f, "iracing", 5), null);
  assert.equal(tracadoDaPista(f, "f1-25", null), null);
  assert.equal(tracadoDaPista({ ...f, pistas: [] }, "f1-25", 5), null);
  const lista = [{ jogo: "f1-25", pista: 5 }, { jogo: "f1-25", pista: 7 }];
  assert.equal(emPreparacao({ ...f, em_preparacao: lista }, "f1-25", 7), true);
  assert.equal(emPreparacao({ ...f, em_preparacao: lista }, "f1-25", 5), false, "já tem traçado");
  assert.equal(emPreparacao({ ...f, em_preparacao: lista }, "iracing", 7), false);
  assert.equal(emPreparacao(f, "f1-25", 7), false, "sem lista");
});

test("projetar: 1 grau de latitude ≈ 111 km e z cresce para sul", () => {
  const [a, b] = projetar([[0, 0], [0, 1]], [0, 0]);
  assert.ok(Math.abs(b[1] - a[1] + 111_195) < 1);
  const ida = paraGraus([[300, -200]], 7.4, 45.2);
  const [p] = projetar(ida, [7.4, 45.2]);
  assert.ok(Math.abs(p[0] - 300) < 0.01 && Math.abs(p[1] + 200) < 0.01);
});

test("reamostrar: pontos à mesma distância numa volta fechada", () => {
  const q: P[] = [[0, 0], [100, 0], [100, 100], [0, 100]];
  const r = reamostrar(q, 8);
  assert.equal(r.length, 8);
  assert.deepEqual(r[1], [50, 0]);
  assert.deepEqual(r[7], [0, 50]);
});

test("alinhar recupera rotação, espelho, partida e sentido", () => {
  const jogo = forma(300);
  // O "real": o jogo rodado 70°, espelhado, deslocado, com outra partida e ao contrário.
  const ang = (70 * Math.PI) / 180;
  let real: P[] = jogo.map((p) => [p[0] * Math.cos(ang) - p[1] * Math.sin(ang) + 900, -(p[0] * Math.sin(ang) + p[1] * Math.cos(ang)) - 400]);
  real = [...real.slice(117), ...real.slice(0, 117)].reverse();
  // Partida do real a meio de duas amostras (o caso pior para o erro).
  real = real.map((p, i) => { const q = real[(i + 1) % real.length]; return [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]; });
  const t = tracado(paraGraus(real.filter((_, i) => i % 3 === 0)));
  const al = alinhar(jogo, projetar(t.lonlat));
  assert.ok(al, "alinhado");
  assert.ok(al.erro_m < 5, `erro ${al.erro_m}`);
  assert.ok(Math.abs(Math.hypot(...al.a) - 1) < 0.01);
  // Cada ponto do real cai em cima do jogo.
  const noJogo = realNoJogo(t, al);
  for (const p of noJogo.filter((_, i) => i % 10 === 0)) {
    const d = Math.min(...jogo.map((j) => Math.hypot(j[0] - p[0], j[1] - p[1])));
    assert.ok(d < 10, `ponto a ${d} m`);
  }
});

test("alinhar recusa uma pista que não encaixa", () => {
  const jogo = forma(300);
  const outra: P[] = Array.from({ length: 200 }, (_, i) => {
    const t = (2 * Math.PI * i) / 200;
    return [900 * Math.cos(t), 150 * Math.sin(t)];
  });
  assert.equal(alinhar(jogo, outra), null);
  // A mesma forma, mas 3× maior: a escala não bate certo (o jogo está em metros).
  assert.equal(alinhar(jogo, jogo.map((p) => [p[0] * 3, p[1] * 3])), null);
  assert.equal(alinhar(jogo.slice(0, 5), jogo), null);
});

test("zonas de travagem: do ponto de travagem até à curva, pelo contorno", () => {
  // Reta de 1000 m de 10 em 10 m e regresso: a curva 1 aos 600 m.
  const ida: P[] = Array.from({ length: 101 }, (_, i) => [i * 10, 0]);
  const volta: P[] = Array.from({ length: 99 }, (_, i) => [990 - i * 10, 50]);
  const m = { pts: [...ida, ...volta], curvas: [[1, 600, 0], [2, 0, 50]] as [number, number, number][] };
  const z = zonasTravagem(m, [
    { curva: 1, travagem_m: 520 },
    { curva: 2, travagem_m: null },
    { curva: 3, travagem_m: 100 },
    { curva: 1, travagem_m: 700 },
  ]);
  assert.equal(z.length, 1);
  assert.equal(z[0].n, 1);
  assert.deepEqual(z[0].pts[0], [520, 0]);
  assert.deepEqual(z[0].pts.at(-1), [600, 0]);
  // Longe demais (mais de 400 m antes da curva): fica de fora.
  assert.equal(zonasTravagem(m, [{ curva: 1, travagem_m: 100 }]).length, 0);
  // Travagem depois do vértice (o que só o desvio do primeiro ponto explicaria): fora.
  assert.equal(zonasTravagem(m, [{ curva: 1, travagem_m: 610 }]).length, 0);
});

test("numeração real: só curvas com par único e perto", () => {
  const jogo = forma(300);
  const t = tracado(paraGraus(jogo.filter((_, i) => i % 3 === 0)), []);
  const al = alinhar(jogo, projetar(t.lonlat));
  assert.ok(al);
  const centro: P = [t.lonlat.reduce((s, p) => s + p[0], 0) / t.lonlat.length, t.lonlat.reduce((s, p) => s + p[1], 0) / t.lonlat.length];
  // Curvas do OSM nos mesmos sítios das do jogo 1 e 2, com outra numeração (3 e 4).
  const emGraus = (p: P) => {
    const k = (Math.PI / 180) * 6_371_008.8;
    // Inverte `aplicar` (aqui a ≈ 1 e sem espelho, porque o real é o próprio jogo).
    const inv = [p[0] - al.b[0], p[1] - al.b[1]];
    return [centro[0] + inv[0] / (k * Math.cos((centro[1] * Math.PI) / 180)), centro[1] - inv[1] / k] as P;
  };
  const c1 = jogo[10];
  const c2 = jogo[150];
  const comCurvas = { ...t, curvas: [[3, ...emGraus(c1)], [4, ...emGraus(c2)]] as [number, number, number][] };
  const m = { pts: jogo, curvas: [[1, c1[0], c1[1]], [2, c2[0], c2[1]], [5, 0, 0]] as [number, number, number][] };
  const n = numeracaoReal(m, comCurvas, al);
  assert.equal(n.get(1), 3);
  assert.equal(n.get(2), 4);
  assert.equal(n.has(5), false);
  assert.equal(numeracaoReal(m, t, al).size, 0);
  // Duas curvas do jogo em cima da mesma curva real: não se adivinha.
  const m2 = { pts: jogo, curvas: [[1, c1[0], c1[1]], [2, c1[0] + 5, c1[1]]] as [number, number, number][] };
  assert.equal(numeracaoReal(m2, comCurvas, al).size, 0);
  assert.ok(aplicar(al, [0, 0]));
});
