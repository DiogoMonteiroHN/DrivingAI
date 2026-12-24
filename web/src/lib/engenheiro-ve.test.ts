import { test } from "node:test";
import assert from "node:assert/strict";
import { factos, frases, resumo, semFrases, type TextosFrases } from "./engenheiro-ve.ts";
import type { CurvaAvancada, LadoCurva } from "./avancado-grafico.ts";
import type { Amostra } from "./volta-ficheiro.ts";
import pt from "../i18n/dictionaries/pt.json" with { type: "json" };

/** 2000 m, uma amostra por metro; `kmh(d)` manda na velocidade e no tempo. */
function volta(kmh: (d: number) => number): Amostra[] {
  let t = 0;
  return Array.from({ length: 2001 }, (_, d) => {
    if (d > 0) t += 3600 / kmh(d - 1);
    return { d, t: Math.round(t), kmh: kmh(d), acel: 1, trav: 0, vol: 0, mudanca: 5 };
  });
}
const IGUAL = volta(() => 180);
const lado = (x: Partial<LadoCurva> = {}): LadoCurva =>
  ({ travagemM: 1000, entradaKmh: 300, vminKmh: 100, saidaKmh: 160, aceleracaoM: 1150, mudanca: 3, ms: 5000, ...x });
const curva = (n: number, w0: number, a: Partial<LadoCurva>, difMs: number | null): CurvaAvancada =>
  ({ curva: n, w0, w1: w0 + 200, apice: w0 + 100, a: lado(a), b: lado(), difMs });
const T = pt.conta.avancado.frases as TextosFrases;

test("a frase do exemplo: travagem e saída, com o custo", () => {
  const f = factos(IGUAL, IGUAL, [curva(8, 950, { travagemM: 986, saidaKmh: 151 }, 290)], 2000);
  assert.deepEqual(frases(f, T, ","), [{
    texto: "Curva 8: travas 14 m mais cedo e sais 9 km/h mais devagar. Custa 0,29 s.", de: 950, ate: 1150, curva: 8, ms: 290,
  }]);
});

test("no máximo três, da maior perda para a menor", () => {
  const l = [curva(1, 100, { saidaKmh: 150 }, 60), curva(2, 500, { saidaKmh: 150 }, 200), curva(3, 900, { saidaKmh: 150 }, 90), curva(4, 1300, { saidaKmh: 150 }, 120)];
  assert.deepEqual(factos(IGUAL, IGUAL, l, 2000).map((x) => x.curva), [2, 4, 3]);
});

test("sem perda clara ou sem prova não há frase", () => {
  // 0,049 s não chega; 4 m de travagem, 2 km/h e 9 m de acelerador também não.
  assert.deepEqual(factos(IGUAL, IGUAL, [curva(1, 100, { saidaKmh: 100 }, 49)], 2000), []);
  assert.deepEqual(factos(IGUAL, IGUAL, [curva(1, 100, { travagemM: 996, vminKmh: 98, saidaKmh: 158, aceleracaoM: 1159 }, 300)], 2000), []);
  // Perde tempo, mas a única diferença clara é a favor (trava mais tarde): não se inventa a causa.
  assert.deepEqual(factos(IGUAL, IGUAL, [curva(1, 100, { travagemM: 1010 }, 300)], 2000), []);
  // Sem medida de um dos lados.
  assert.deepEqual(factos(IGUAL, IGUAL, [curva(1, 100, { saidaKmh: 100 }, null)], 2000), []);
});

test("trava mais tarde mas leva menos velocidade: dizem-se as duas coisas", () => {
  const f = factos(IGUAL, IGUAL, [curva(4, 900, { travagemM: 1012, vminKmh: 92 }, 110)], 2000);
  assert.equal(frases(f, T, ",")[0].texto, "Curva 4: travas 12 m mais tarde e levas menos 8 km/h no meio da curva. Custa 0,11 s.");
});

test("poucas amostras: uma diferença de travagem menor do que a malha é ruído", () => {
  const rala = IGUAL.filter((x) => x.d % 10 === 0); // 10 m entre amostras: só acima de 20 m
  const c = (m: number) => [curva(1, 950, { travagemM: 1000 - m }, 200)];
  assert.deepEqual(factos(rala, rala, c(18), 2000), []);
  assert.equal(factos(rala, rala, c(22), 2000).length, 1);
});

test("retas: só com velocidade medida a menos", () => {
  // B anda a 216 km/h dos 1200 aos 1800 m e A a 180: 600 m a 20 ms contra 16,667 ms = 2 s.
  const b = volta((d) => (d >= 1200 && d < 1800 ? 216 : 180));
  const [f] = factos(IGUAL, b, [curva(1, 1000, {}, 0)], 2000);
  assert.deepEqual([f.tipo, f.curva, f.de, f.ate, f.difMs], ["reta", 1, 1200, 2000, 2000]);
  assert.equal(frases([f], T, ",")[0].texto, "Reta a seguir à curva 1: entras 36 km/h mais devagar e a tua velocidade máxima é 36 km/h mais baixa. Custa 2,00 s.");
  // Da meta à primeira curva.
  const c = volta((d) => (d < 600 ? 216 : 180));
  assert.match(frases(factos(IGUAL, c, [curva(1, 1000, {}, 0)], 2000), T, ",")[0].texto, /^Reta da meta: /);
});

test("resumo e volta sem perdas claras", () => {
  const R = pt.conta.avancado.resumo;
  assert.equal(resumo(506, "a volta 4", "a volta 2", R, ","), "A volta 4 foi 0,506 s mais lenta do que a volta 2.");
  assert.equal(resumo(-80, "a volta 4", "a volta 2", R, ","), "A volta 4 foi 0,080 s mais rápida do que a volta 2.");
  assert.match(resumo(0, "a volta 4", "a volta 2", R, ","), /mesmo tempo/);
  assert.match(semFrases([curva(1, 100, {}, 10)], R, ","), /perda clara/);
  assert.match(semFrases([curva(1, 100, {}, -60), curva(5, 900, {}, -180)], R, ","), /curva 5.*0,18 s/);
});
