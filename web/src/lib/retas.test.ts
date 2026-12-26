// Todos os números são inventados: a pista de 4800 m de `equipa-exemplo.ts`, com quatro curvas.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { MedidaCurva } from "./debrief.ts";
import { corridaExemplo, ficheiroExemplo } from "./equipa-exemplo.ts";
import type { Coluna } from "./extras-formato.ts";
import { factosRetas, retas, type VoltaReta } from "./retas.ts";

const L = 4800;
const CHEIA = 3800;
const limpas = corridaExemplo.laps.slice(7);
const RETAS = retas(limpas, L);
const lidas: VoltaReta[] = limpas.map(({ numero, tempo_ms, microsetores_ms }) => {
  const { comprimentoM, passoRapidoM: passoM, canais: { ers_kj, mguk_kw } } = ficheiroExemplo(numero, tempo_ms);
  return { numero, comprimentoM, passoM, ers_kj, mguk_kw, microsetores_ms };
});
const factos = (vs: VoltaReta[], corrida = true, rs = RETAS) => Object.fromEntries(factosRetas(rs, vs, CHEIA, corrida).map((f) => [f.chave, f.valores]));
/** As mesmas voltas com a bateria mudada em cada metro. */
const bateria = (mudar: (m: number, kj: number, volta: number) => number | null) =>
  lidas.map((v) => ({ ...v, ers_kj: v.ers_kj!.map((kj, k) => mudar(k * v.passoM, kj!, v.numero)) }));

test("as retas: de ir a fundo até travar, só as que têm um microssetor inteiro, e a da meta passa a linha", () => {
  assert.deepEqual(RETAS.map(({ de, ate, ini, fim, meta, limpa, micros }) => [de, ate, Math.round(ini), fim, meta, limpa, micros]), [
    [1, 2, 900, 1500, false, true, [5, 6]],
    [2, 3, 1706, 3300, false, true, [9, 10, 11, 12, 13, 14, 15]],
    // Entre a 3 e a 4 há 300 m: não chega.
    [4, 1, 4000, 5500, true, true, [20, 21, 22, 23, 24, 25, 26]],
  ]);
  assert.deepEqual(retas([], L), []);
  assert.deepEqual(retas(limpas.map(() => ({ corner_metrics: null })), L), []);
});

test("uma curva que se faz a fundo não corta a reta; uma sem o ponto de acelerar não começa nenhuma", () => {
  const com = (curva: number, mudar: Partial<MedidaCurva>, quantas = limpas.length) => limpas.map((v, i) => ({
    corner_metrics: v.corner_metrics!.map((m) => (m.curva === curva && i < quantas ? { ...m, ...mudar } : m)),
  }));
  const nomes = (vs: Parameters<typeof retas>[0]) => retas(vs, L).map((r) => `${r.de}-${r.ate}`);
  assert.deepEqual(nomes(com(2, { travagem_m: null, aceleracao_m: null })), ["1-3", "4-1"]);
  // Trava na 2 e nunca chega a fundo antes da 3: de lá não sai reta nenhuma, e a 1 acaba na 2.
  assert.deepEqual(nomes(com(2, { aceleracao_m: null })), ["1-2", "4-1"]);
  // Uma volta sem a medida não muda nada.
  assert.deepEqual(nomes(com(2, { travagem_m: null, aceleracao_m: null }, 1)), ["1-2", "2-3", "4-1"]);
});

/** 16 voltas numa pista com uma curva (a 3) entre a 2 e a 4, em que só se mediu travagem em algumas: a bateria desce
 *  entre a 2 e a 4, e quem travou a meio demorou lá mais e gastou menos. Tudo inventado. */
const comCurvaAMeio = (mediram: number, faltaONumero = false) => {
  const voltas = Array.from({ length: 16 }, (_, i) => i + 1);
  // Alterna: assim os dois grupos têm o mesmo combustível, e a diferença só vem de travar a meio.
  const travou = (n: number) => n % 2 === 0 && n / 2 <= mediram;
  const m = (curva: number, travagem_m: number, aceleracao_m: number): MedidaCurva => ({ curva, travagem_m, vmin_kmh: 100, aceleracao_m, delta_ms: 0 });
  const curvas = voltas.map((n) => ({ corner_metrics: [m(1, 700, 900), m(2, 1500, 1700), ...(travou(n) && !faltaONumero ? [m(3, 2500, 2600)] : []), m(4, 3300, 3500), m(5, 3800, 4000)] }));
  const vs = voltas.map((numero): VoltaReta => ({
    ...lidas[0], numero, ers_kj: ficheiroExemplo(travou(numero) ? 9 : 8, null).canais.ers_kj,
    microsetores_ms: Array.from({ length: 24 }, (_, k) => (k !== 12 ? 3_500 : travou(numero) ? 3_600 : numero === 16 ? 3_540 : 3_500)),
  }));
  return { curvas, vs };
};

test("com uma curva por medir a meio, gastar mais não 'deu tempo': foi ter travado ou não", () => {
  const { curvas, vs } = comCurvaAMeio(7);
  const rs = retas(curvas, L);
  // Sete em dezasseis não chegam para a curva cortar a reta, mas chegam para se saber que está lá.
  assert.deepEqual(rs.map((r) => [r.de, r.ate, r.limpa]), [[1, 2, true], [2, 4, false], [5, 1, true]]);
  assert.deepEqual(factos(vs, true, rs).reta_gasta, { de: 2, ate: 4, meta: 0, pct: 42 });
  assert.equal(factos(vs, true, rs).reta_tempo, undefined);
  assert.equal(factos(vs, true, rs.map((r) => ({ ...r, limpa: true }))).reta_tempo.ms, 100, "era isto que se dizia");
  // Basta uma volta a tê-la medido.
  assert.equal(retas(comCurvaAMeio(1).curvas, L)[1].limpa, false);
});

test("com os números oficiais, um que falta entre as duas também diz que há lá uma curva", () => {
  const { curvas } = comCurvaAMeio(7, true);
  assert.deepEqual(retas(curvas, L, true).map((r) => [r.de, r.ate, r.limpa]), [[1, 2, true], [2, 4, false], [5, 1, true]]);
  // Sem eles, os números são só a ordem em que a app as achou.
  assert.equal(retas(curvas, L)[1].limpa, true);
  // Na da meta, se a primeira medida não é a 1 há curvas antes dela.
  const semA1 = curvas.map((v) => ({ corner_metrics: v.corner_metrics.filter((m) => m.curva !== 1) }));
  assert.deepEqual(retas(semA1, L, true).filter((r) => r.meta).map((r) => [r.ate, r.limpa]), [[2, false]]);
});

test("onde a bateria mais desce, onde acaba antes de travar, e o tempo que gastar mais lá deu", () => {
  assert.deepEqual(factos(lidas), {
    reta_gasta: { de: 2, ate: 3, meta: 0, pct: 42 }, reta_tempo: { de: 2, ate: 3, meta: 0, ms: 70 }, reta_vazia: { de: 2, ate: 3, meta: 0, n: 7, total: 7 },
  });
  // Na qualificação, acabar a reta sem bateria é o certo.
  assert.equal(factos(lidas, false).reta_vazia, undefined);
  assert.deepEqual(factosRetas(RETAS, lidas, 0, true), []);
});

test("sem ficheiros que cheguem, ou sem o canal da bateria: nada", () => {
  assert.deepEqual(factosRetas(RETAS, [], CHEIA, true), []);
  assert.deepEqual(factosRetas(RETAS, lidas.slice(0, 2), CHEIA, true), []);
  assert.deepEqual(factosRetas(RETAS, lidas.map((v) => ({ ...v, ers_kj: undefined })), CHEIA, true), []);
  assert.deepEqual(factosRetas([], lidas, CHEIA, true), []);
});

test("um buraco pequeno na leitura não estraga; nas pontas, ou grande, não se sabe", () => {
  assert.equal(factos(bateria((m, kj) => (m > 2000 && m < 2100 ? null : kj))).reta_gasta.pct, 42);
  for (const [de, ate] of [[2000, 2300], [1690, 1720], [3290, 3310]]) assert.equal(factos(bateria((m, kj) => (m > de && m < ate ? null : kj))).reta_gasta?.de === 2, false, `${de}-${ate}`);
});

test("a reta da meta precisa da volta seguinte: sem ela não se inventa o resto", () => {
  // Desce 1500 kJ entre os 4000 m e a travagem da curva 1 da volta seguinte.
  const meta = bateria((m) => (m >= 4000 ? 2000 - (m - 4000) : m <= 700 ? 1200 - m : 2000));
  assert.deepEqual(factos(meta).reta_gasta, { de: 4, ate: 1, meta: 1, pct: 39 });
  assert.equal(factosRetas(RETAS, meta, CHEIA, true).find((f) => f.chave === "reta_gasta")!.medidas, 6, "a última não tem seguinte");
  assert.equal(factos(meta.filter((v) => v.numero % 2 === 0)).reta_gasta, undefined);
});

test("chegar com bateria mas sem ajuda não é ficar sem ela: no carro de 2026 é o jogo que a corta", () => {
  assert.equal(factos(bateria((_, kj) => kj + 700)).reta_vazia, undefined);
  // Quase vazia, mas ainda a gastar: também não.
  const aGastar = lidas.map((v) => ({ ...v, mguk_kw: v.mguk_kw!.map((): number => 120) }));
  assert.equal(factos(aGastar).reta_vazia, undefined);
  // Sem esse canal, decide a bateria.
  assert.equal(factos(lidas.map((v) => ({ ...v, mguk_kw: undefined }))).reta_vazia.n, 7);
  // Travar uns metros mais cedo já carrega: não esconde que chegou vazia. Em menos de metade das voltas não conta.
  assert.equal(factos(bateria((m, kj) => (m > 3280 ? 600 : kj))).reta_vazia.n, 7);
  assert.equal(factos(bateria((m, kj, n) => (n > 10 && m > 2800 && m < 3300 ? 900 : kj))).reta_vazia, undefined);
});

test("gastar mais só se diz que deu tempo com os dois grupos parecidos e quase todos os pares a favor", () => {
  const micros = (ms: (numero: number, k: number) => number): VoltaReta[] => lidas.map((v) => ({ ...v, microsetores_ms: Array.from({ length: 24 }, (_, k) => ms(v.numero, k)) }));
  assert.equal(factos(micros(() => 3_500)).reta_tempo, undefined, "o mesmo tempo");
  assert.equal(factos(micros((n) => (n % 2 ? 3_500 : 3_520))).reta_tempo, undefined, "gastou mais e demorou mais");
  assert.equal(factos(micros((n) => (n % 2 ? 3_500 : 3_497))).reta_tempo, undefined, "21 ms: não se nota");
  assert.equal(factos(micros((n) => (n === 8 ? 3_600 : n % 2 ? 3_500 : 3_480))).reta_tempo, undefined, "uma das que gastaram mais foi mais lenta do que as outras");
  // Sem microssetores, ou com outra divisão, não há tempo que se possa comparar.
  for (const microsetores_ms of [null, [90_000]]) assert.equal(factos(lidas.map((v) => ({ ...v, microsetores_ms }))).reta_tempo, undefined);
  // Gastou sempre o mesmo.
  const igual: Coluna = ficheiroExemplo(8, null).canais.ers_kj!;
  assert.equal(factos(lidas.map((v) => ({ ...v, ers_kj: igual }))).reta_tempo, undefined);
  // As que gastaram mais foram todas no fim, com menos combustível: não era só da bateria.
  const longa = [1, 2, 3, 4, 5, 6, 7, 8].map((numero): VoltaReta => ({ ...lidas[0], numero, ers_kj: ficheiroExemplo(numero > 4 ? 8 : 9, null).canais.ers_kj, microsetores_ms: Array.from({ length: 24 }, () => (numero > 4 ? 3_480 : 3_500)) }));
  assert.equal(factos(longa).reta_tempo, undefined);
});
