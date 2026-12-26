// Todos os números são inventados.
import assert from "node:assert/strict";
import { test } from "node:test";
import { curvaMelhor, curvasMedidas, eCostume, setorAGanhar, voltaMaisRapida } from "./curva-ganhar.ts";
import type { VoltaDebrief } from "./debrief.ts";
import { factosEquipa } from "./equipa-factos.ts";

const volta = (numero: number, tempo_ms: number | null, mais: Partial<VoltaDebrief> = {}): VoltaDebrief =>
  ({ numero, tempo_ms, valida: true, s1_ms: null, s2_ms: null, s3_ms: null, microsetores_ms: null, corner_metrics: null, ...mais });
const semParagem = () => false;

/** Voltas com o tempo feito em cada curva; a perda é a que a app mede: contra a mais rápida das voltas anteriores. */
function corrida(voltas: Record<number, number>[], semMedida: (n: number, curva: number) => boolean = () => false): VoltaDebrief[] {
  let ref: { ms: number; curvas: Record<number, number> } | null = null;
  return voltas.map((curvas, i) => {
    const ms = 70_000 + Object.values(curvas).reduce((a, b) => a + b, 0);
    const v = volta(i + 1, ms, {
      corner_metrics: Object.entries(curvas).filter(([c]) => !semMedida(i + 1, Number(c)))
        .map(([c, x]) => ({ curva: Number(c), delta_ms: ref && x - ref.curvas[Number(c)], travagem_m: null, vmin_kmh: null, aceleracao_m: null })),
    });
    if (!ref || ms < ref.ms) ref = { ms, curvas };
    return v;
  });
}
const DUAS_PARTES = [
  // Primeira parte: em ambas anda sempre igual. A 5 já lhe custa um pouco mais do que na volta de referência.
  { 2: 6000, 5: 7000 }, ...[60, 50, 70, 55].map((x) => ({ 2: 6000, 5: 7000 + x })),
  // Segunda parte, com pneus novos: numa volta (a 7) acerta a curva 2, e nunca mais.
  { 2: 5990, 5: 6900 }, { 2: 5700, 5: 6880 }, ...[60, 40, 70, 55, 60].map((x) => ({ 2: 5990, 5: 6880 + x })),
];

test("a curva que mais custa conta-se contra a melhor volta, e não contra a melhor até ali", () => {
  const laps = corrida(DUAS_PARTES);
  const [melhor, limpas] = [voltaMaisRapida(laps)!, laps.slice(1)];
  assert.equal(melhor.numero, 7);
  const por = (xs: ReturnType<typeof curvasMedidas>) => Object.fromEntries(xs.map(({ curva, ms, n, ateAli }) => [curva, [ms, n, ateAli]]));
  // Contra a volta 7, a curva 2 custa-lhe quase três décimas em quase todas as voltas.
  assert.deepEqual(por(curvasMedidas(laps, limpas, semParagem)), { 2: [290, 10, false], 5: [65, 10, false] });
  // Pela mediana do que a app mediu volta a volta, dizia-se que era a 5: metade das voltas da 2 dá zero.
  assert.deepEqual(por(curvasMedidas(laps, [], semParagem)), { 2: [0, 11, true], 5: [55, 11, true] });
  // O facto da equipa, que é a primeira prioridade, usa a mesma conta.
  const { factos } = factosEquipa({ jogo: "acc", tipo_sessao: "treino", condicoes: null, voltas: laps, frases: {}, equipa: [], resumo: null, consumo: [], setups: [], extras: false });
  assert.deepEqual(factos.find((f) => f.chave === "curva_perde")!.valores, { curva: 2, ms: 290 });
});

test("onde não se sabe quanto a melhor volta fez, ou há poucas voltas limpas, fica a conta de sempre, e diz-se", () => {
  // Na melhor volta a curva 2 ficou por medir.
  const sem = corrida(DUAS_PARTES, (n, curva) => n === 7 && curva === 2);
  const [dois, cinco] = curvasMedidas(sem, sem.slice(1), semParagem);
  assert.deepEqual([dois.ateAli, cinco.ateAli, cinco.ms], [true, false, 65]);
  // Duas voltas limpas além da melhor não chegam.
  const laps = corrida(DUAS_PARTES);
  assert.ok(curvasMedidas(laps, laps.slice(6, 9), semParagem).every((c) => c.ateAli));
  assert.ok(curvasMedidas(laps, laps.slice(6, 10), semParagem).every((c) => !c.ateAli));
  // Uma volta que não contou, ou que é das boxes, nunca é a melhor.
  const invalida = laps.map((v) => (v.numero === 7 ? { ...v, valida: false } : v));
  assert.notEqual(voltaMaisRapida(invalida)!.numero, 7);
  assert.deepEqual(curvasMedidas([], [], semParagem), []);
  assert.deepEqual(curvasMedidas([volta(1, null)], [], semParagem), []);
});

/** O facto da equipa, que é a primeira prioridade; `limpas` e o resto saem dele, como na página. */
const quePerde = (laps: VoltaDebrief[]) =>
  factosEquipa({ jogo: "acc", tipo_sessao: "treino", condicoes: null, voltas: laps, frases: {}, equipa: [], resumo: null, consumo: [], setups: [], extras: false }).factos.find((f) => f.chave === "curva_perde")?.valores;

test("as voltas devagar pelo meio (arrefecer pneus, carregar a bateria) não são tempo perdido", () => {
  const [rapida, devagar] = [(x: number) => ({ 2: 9000 + x, 3: 10_900 }), (x: number) => ({ 2: 18_000 + x, 3: 24_900 })];
  // Quatro a fundo: além da melhor só há duas limpas, e fica a conta de sempre. Só perde na curva 2.
  const quatro = corrida([rapida(150), devagar(0), rapida(0), devagar(100), rapida(140), rapida(160), devagar(200)]);
  assert.deepEqual(quePerde(quatro), { curva: 2, ms: 140, ateAli: 1 });
  // Seis a fundo, com a curva 3 por medir na melhor volta: eram as outras seis que mandavam nela.
  const doze = Array.from({ length: 12 }, (_, i) => (i % 2 ? devagar(i * 10) : rapida(i === 4 ? 0 : 130 + i)));
  assert.deepEqual(quePerde(corrida(doze)), { curva: 2, ms: 137 });
  assert.deepEqual(quePerde(corrida(doze, (n, curva) => n === 5 && curva === 3)), { curva: 2, ms: 137 });
});

test("uma curva que só se mediu em poucas das voltas não é onde ele 'costuma' perder", () => {
  // A 3 faz-se a fundo: só fica medida nas três voltas em que levantou o pé.
  const levantou = [4, 9, 12];
  const catorze = Array.from({ length: 14 }, (_, i) => ({ 2: 9000 + (i === 5 ? 0 : 130 + i), 3: 10_000 + (levantou.includes(i + 1) ? 350 : 0) }));
  const laps = corrida(catorze, (n, curva) => curva === 3 && !levantou.includes(n));
  assert.deepEqual(quePerde(laps), { curva: 2, ms: 138 });
  // Continua na lista curva a curva, com as voltas em que se mediu.
  assert.deepEqual(curvasMedidas(laps, laps.slice(1), semParagem).map((c) => [c.curva, c.n, c.de, eCostume(c)]), [[2, 12, 12, true], [3, 3, 13, false]]);
  // Contam as voltas que se podiam medir, e não todas as limpas: a pista mudou de condição na 11 e daí em diante
  // não se sabe contra que volta a app mediu.
  const muda = corrida(Array.from({ length: 30 }, (_, i) => ({ 2: 9000 + (i === 3 ? 0 : 130 + i), 3: 10_000 })));
  muda[10] = { ...muda[10], corner_metrics: muda[10].corner_metrics!.map((m) => ({ ...m, delta_ms: null })) };
  assert.deepEqual(quePerde(muda), { curva: 2, ms: 136 });
});

test("a melhor curva: as que só se sabem contra a melhor volta até ali não tapam as outras", () => {
  const c = (curva: number, ms: number, ateAli = false) => ({ curva, ms, n: 9, de: 9, ateAli });
  assert.equal(curvaMelhor([c(1, -40), c(2, 60), c(3, -300, true)])!.curva, 1);
  assert.equal(curvaMelhor([c(1, 10), c(3, -300, true)]), null, "a que ganha só ganha a uma volta mais lenta");
  assert.equal(curvaMelhor([c(1, -40, true), c(3, -300, true)])!.curva, 3, "sem nenhuma certa, é o que há, e a frase di-lo");
  assert.equal(curvaMelhor([c(1, -19)]), null);
  assert.equal(curvaMelhor([]), null);
});

test("o setor a ganhar: o que a melhor volta mais deixou para o melhor do piloto; menos de 20 ms não é nada", () => {
  const s = (numero: number, tempo_ms: number, [s1_ms, s2_ms, s3_ms]: (number | null)[], valida = true) => volta(numero, tempo_ms, { s1_ms, s2_ms, s3_ms, valida });
  const laps = [s(1, 90_000, [30_000, 30_500, 29_500]), s(2, 90_300, [29_900, 30_600, 29_800]), s(3, 90_600, [30_300, 30_150, 30_150]), s(4, 88_000, [28_000, 30_000, 30_000], false)];
  assert.deepEqual(setorAGanhar(laps), { setor: 2, ms: 350 });
  assert.equal(setorAGanhar(laps.map((v) => ({ ...v, s2_ms: null, s1_ms: 30_000 }))), null);
  assert.equal(setorAGanhar(laps.slice(0, 1)), null, "com uma volta não há melhor setor");
  assert.equal(setorAGanhar([]), null);
});
