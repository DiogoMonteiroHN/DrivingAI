import { test } from "node:test";
import assert from "node:assert/strict";
import { analisar, claros, fecho, frases, resumo, type TextosFrases, type TextosResumo } from "./engenheiro-ve.ts";
import type { CurvaAvancada, LadoCurva } from "./avancado-grafico.ts";
import type { Amostra } from "./volta-ficheiro.ts";
import pt from "../i18n/dictionaries/pt.json" with { type: "json" };
import br from "../i18n/dictionaries/br.json" with { type: "json" };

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
  ({ pedal: "trava", travagemM: 1000, semFundoM: 0, entradaKmh: 300, vminKmh: 100, saidaKmh: 160, aceleracaoM: 1150, mudanca: 3, ms: 5000, ...x });
const curva = (n: number, w0: number, a: Partial<LadoCurva>, difMs: number | null): CurvaAvancada =>
  ({ curva: n, w0, w1: w0 + 200, apice: w0 + 100, soNoMapa: false, com: [], a: lado(a), b: lado(), difMs });
const T = pt.conta.avancado.frases as TextosFrases;
const R = pt.conta.avancado.resumo as TextosResumo;
const factos = (a: Amostra[], b: Amostra[], curvas: CurvaAvancada[]) => claros(analisar(a, b, curvas, 2000));
/** O que se diz depois das frases. */
const fim = (a: Amostra[], b: Amostra[], curvas: CurvaAvancada[]) => fecho(analisar(a, b, curvas, 2000), factos(a, b, curvas), R, ",");

test("a frase do exemplo: travagem e saída, com o custo", () => {
  const f = factos(IGUAL, IGUAL, [curva(8, 950, { travagemM: 986, saidaKmh: 151 }, 290)]);
  assert.deepEqual(frases(f, T, ","), [{
    texto: "Curva 8: travas 14 m mais cedo e sais 9 km/h mais devagar. Custa 0,29 s.", de: 950, ate: 1150, curva: 8, ms: 290,
  }]);
});

test("no máximo três, da maior perda para a menor", () => {
  const l = [curva(1, 100, { saidaKmh: 150 }, 60), curva(2, 500, { saidaKmh: 150 }, 200), curva(3, 900, { saidaKmh: 150 }, 90), curva(4, 1300, { saidaKmh: 150 }, 120)];
  assert.deepEqual(factos(IGUAL, IGUAL, l).map((x) => x.curva), [2, 4, 3]);
});

test("sem perda clara ou sem prova não há frase", () => {
  // 0,049 s não chega; 4 m de travagem, 2 km/h e 9 m de acelerador também não.
  assert.deepEqual(factos(IGUAL, IGUAL, [curva(1, 100, { saidaKmh: 100 }, 49)]), []);
  assert.deepEqual(factos(IGUAL, IGUAL, [curva(1, 100, { travagemM: 996, vminKmh: 98, saidaKmh: 158, aceleracaoM: 1159 }, 300)]), []);
  // Perde tempo, mas a única diferença clara é a favor (trava mais tarde): não se inventa a causa.
  assert.deepEqual(factos(IGUAL, IGUAL, [curva(1, 100, { travagemM: 1010 }, 300)]), []);
  // Sem medida de um dos lados.
  assert.deepEqual(factos(IGUAL, IGUAL, [curva(1, 100, { saidaKmh: 100 }, null)]), []);
});

test("trava mais tarde mas leva menos velocidade: dizem-se as duas coisas", () => {
  const f = factos(IGUAL, IGUAL, [curva(4, 900, { travagemM: 1012, vminKmh: 92 }, 110)]);
  assert.equal(frases(f, T, ",")[0].texto, "Curva 4: travas 12 m mais tarde e levas menos 8 km/h no meio da curva. Custa 0,11 s.");
});

test("poucas amostras: uma diferença de travagem menor do que a malha é ruído", () => {
  const rala = IGUAL.filter((x) => x.d % 10 === 0); // 10 m entre amostras: só acima de 20 m
  const c = (m: number) => [curva(1, 950, { travagemM: 1000 - m }, 200)];
  assert.deepEqual(factos(rala, rala, c(18)), []);
  assert.equal(factos(rala, rala, c(22)).length, 1);
});

test("contra um rival, medido de 5 em 5 m, menos de 5 m a travar não é diferença", () => {
  const c = (m: number) => [curva(1, 950, { travagemM: 1000 - m }, 200)];
  const contra = (m: number) => claros(analisar(IGUAL, IGUAL, c(m), 2000, 5)).length;
  assert.deepEqual([contra(4), contra(5), contra(12)], [0, 0, 1]);
});

test("um buraco antes da travagem: o metro arredondado não o esconde", () => {
  // A volta A não tem nada entre os 970,6 e os 1000,6 m: trava aos 1000,6 m, que se lê 1001.
  const s = IGUAL.map((x) => ({ ...x, d: x.d + 0.6 }));
  const a = s.filter((x) => x.d < 971 || x.d > 1000);
  const c = [{ ...curva(1, 950, { travagemM: 1001 }, 200), b: lado({ travagemM: 1021 }) }];
  assert.deepEqual(factos(a, s, c), []);
  assert.equal(factos(s, s, c).length, 1);
});

test("retas: um buraco não esconde nem inventa a velocidade máxima", () => {
  // As duas voltas chegam aos 197 km/h, mas a escolhida não tem amostras nesse bocado (40 m).
  const v = (d: number) => (d >= 1500 && d < 1530 ? 197 : 180);
  const b = volta((d) => (d >= 1200 && d < 1230 ? 190 : v(d)));
  const a = volta(v).filter((x) => x.d <= 1495 || x.d >= 1535);
  const [f] = analisar(a, b, [curva(1, 1000, {}, 0)], 2000).filter((x) => x.tipo === "reta" && x.curva === 1);
  assert.deepEqual(f.provas.map((p) => p.tipo), ["entradaReta"]);
});

test("quem larga o acelerador muito antes de travar: diz-se, e a velocidade a que entra também", () => {
  const um = (a: Partial<LadoCurva>) => frases(factos(IGUAL, IGUAL, [curva(14, 950, a, 350)]), T, ",")[0]?.texto;
  assert.equal(um({ semFundoM: 79, entradaKmh: 287 }), "Curva 14: andas mais 79 m sem ir a fundo antes de travar e entras 13 km/h mais devagar. Custa 0,35 s.");
  // Sem se saber onde largou, fica a velocidade.
  assert.equal(um({ semFundoM: null, entradaKmh: 287 }), "Curva 14: entras 13 km/h mais devagar. Custa 0,35 s.");
  // 4 km/h e 9 m não chegam, e entrar mais depressa não explica uma perda.
  assert.equal(um({ semFundoM: 9, entradaKmh: 296 }), undefined);
  assert.equal(um({ entradaKmh: 320 }), undefined);
});

test("retas: só com velocidade medida a menos", () => {
  // B anda a 200 km/h dos 1200 aos 1800 m e A a 180: 600 m a 20 ms contra 18 ms = 1,2 s.
  const b = volta((d) => (d >= 1200 && d < 1800 ? 200 : 180));
  const [f] = factos(IGUAL, b, [curva(1, 1000, {}, 0)]);
  assert.deepEqual([f.tipo, f.curva, f.de, f.ate, f.difMs], ["reta", 1, 1200, 2000, 1200]);
  assert.equal(frases([f], T, ",")[0].texto, "Reta a seguir à curva 1: entras 20 km/h mais devagar e a tua velocidade máxima é 20 km/h mais baixa. Custa 1,20 s.");
  // Da meta à primeira curva.
  const c = volta((d) => (d < 600 ? 200 : 180));
  assert.match(frases(factos(IGUAL, c, [curva(1, 1000, {}, 0)]), T, ",")[0].texto, /^Reta da meta: /);
});

test("uma curva só do mapa, feita a fundo, é um bocado da reta; se alguém levanta o pé, é uma curva", () => {
  const b = volta((d) => (d >= 1200 && d < 1800 ? 200 : 180));
  const fundo = { pedal: "fundo", travagemM: null, aceleracaoM: null } as const;
  const doze = { ...curva(12, 1400, fundo, 400), b: lado(fundo), soNoMapa: true };
  const [f, ...mais] = factos(IGUAL, b, [curva(11, 1000, {}, 0), doze]);
  assert.deepEqual([f.tipo, f.curva, f.de, f.ate, f.difMs, mais.length], ["reta", 11, 1200, 2000, 1200, 0]);
  const levanta = { ...doze, a: lado({ pedal: "levanta", travagemM: 1420, saidaKmh: 150 }) };
  assert.equal(frases(factos(IGUAL, IGUAL, [curva(11, 1000, {}, 0), levanta]), T, ",")[0].texto,
    "Curva 12: levantas o pé onde a outra volta vai a fundo e sais 10 km/h mais devagar. Custa 0,40 s.");
});

/** Uma curva que só o mapa tem, feita a fundo pelas duas voltas. */
const FUNDO = { pedal: "fundo", travagemM: null, semFundoM: null, aceleracaoM: null } as const;
const doMapa = (n: number, w0: number, w1: number, difMs: number | null = 0): CurvaAvancada =>
  ({ ...curva(n, w0, FUNDO, difMs), w1, apice: w0 + 40, b: lado(FUNDO), soNoMapa: true });

test("curva do mapa com o pé levantado até depois do troço: conta como curva, só com velocidades", () => {
  const doze = { ...doMapa(12, 1400, 1550, 300), a: lado({ pedal: null, travagemM: null, aceleracaoM: null, continua: true, entradaKmh: 300, vminKmh: 60, saidaKmh: 120 }) };
  const l = [curva(11, 1000, {}, 0), doze, curva(13, 1700, {}, 0)];
  // A mínima do troço (60 contra 100 km/h) pode já ser da travagem para a 13: não se diz.
  assert.equal(frases(factos(IGUAL, IGUAL, l), T, ",")[0].texto, "Curva 12: sais 40 km/h mais devagar. Custa 0,30 s.");
});

test("entre duas curvas com uma do mapa medida nunca se diz que não há lá nenhuma", () => {
  // 90 m entre a 6 e a 8: curto de mais para ser uma reta, e a 7 mede-se lá.
  const b = volta((d) => (d >= 1200 && d < 1290 ? 240 : 180));
  const l = [curva(6, 1000, {}, 0), { ...doMapa(7, 1205, 1285, 400), a: lado({ ...FUNDO, saidaKmh: 158 }) }, curva(8, 1290, {}, 0)];
  assert.deepEqual(analisar(IGUAL, b, l, 2000).map((x) => [x.tipo, x.nome, x.seguinte]).slice(1, -1),
    [["curva", "6", null], ["entre", "6", 7], ["curva", "7", null], ["entre", "7", 8], ["curva", "8", null]]);
  assert.equal(fim(IGUAL, b, l), "Onde mais perdes: curva 7, 0,40 s. Aí nenhuma medida mostra uma diferença clara.");
});

test("os nomes dos botões e da tabela: curvas juntas, e a última curva antes da reta", () => {
  // Como em Sakhir: a 2 mede-se com a 1, a 3 faz-se a fundo logo a seguir, a 15 mede-se com a 14.
  const [um, tres, quatro, catorze] = [
    { ...curva(1, 200, { saidaKmh: 150 }, 90), com: [{ curva: 2, em: 380 }] }, doMapa(3, 400, 500),
    curva(4, 900, {}, 0), { ...curva(14, 1400, { saidaKmh: 150 }, 80), com: [{ curva: 15, em: 1580 }] },
  ];
  const l = [um, tres, quatro, catorze];
  assert.deepEqual(frases(factos(IGUAL, IGUAL, l), T, ",").map((x) => x.texto),
    ["Curva 1+2: sais 10 km/h mais devagar. Custa 0,09 s.", "Curva 14+15: sais 10 km/h mais devagar. Custa 0,08 s."]);
  const b = volta((d) => ((d >= 400 && d < 900) || d >= 1600 ? 200 : 180));
  assert.deepEqual(frases(factos(IGUAL, b, l), T, ",").map((x) => x.texto.split(":")[0]),
    ["Reta a seguir à curva 3", "Reta a seguir à curva 15", "Curva 1+2"]);
  // Uma curva a fundo já a meio da reta não lhe dá o nome.
  assert.match(frases(factos(IGUAL, b, [um, doMapa(3, 600, 700), quatro, catorze]), T, ",")[0].texto, /^Reta a seguir à curva 2:/);
  // Nas perdas sem prova e nos sítios sem telemetria, o mesmo nome.
  assert.match(fim(IGUAL, IGUAL, [{ ...um, a: lado(), difMs: 120 }, quatro]) ?? "", /^Onde mais perdes: curva 1\+2, /);
  assert.match(fim(IGUAL, IGUAL, [{ ...um, a: lado(), difMs: null }, quatro]) ?? "", /\(curva 1\+2\)/);
});

test("onde mais se ganha: em qualquer troço, também numa reta", () => {
  const rapida = volta((d) => (d >= 1200 && d < 1800 ? 200 : 180));
  assert.equal(fim(rapida, IGUAL, [curva(1, 1000, {}, -90)]), "Não há nenhuma perda clara numa curva ou reta. Onde mais ganhas: reta a seguir à curva 1, 1,20 s.");
  assert.equal(fim(IGUAL, IGUAL, [{ ...curva(1, 1000, {}, -90), com: [{ curva: 2, em: 1150 }] }]),
    "Não há nenhuma perda clara numa curva ou reta. Onde mais ganhas: curva 1+2, 0,09 s.");
});

test("só é reta o que as duas voltas fazem a direito", () => {
  // Trava dos 1500 aos 1520 m (400 ms) numa das voltas: há ali uma curva que ninguém mediu.
  const b = volta((d) => (d >= 1200 && d < 1800 ? 216 : 180));
  const travou = IGUAL.map((x) => (x.d >= 1500 && x.d < 1520 ? { ...x, trav: 0.5 } : x));
  assert.deepEqual(factos(travou, b, [curva(1, 1000, {}, 0)]), []);
  assert.equal(fim(travou, b, [curva(1, 1000, {}, 0)]), "Onde mais perdes: da curva 1 à meta, 2,00 s. Aí não há nenhuma curva medida.");
  // Sem curvas (uma oval), a volta toda não é uma reta: não há nada que dizer aqui.
  assert.deepEqual(analisar(IGUAL, b, [], 2000), []);
  assert.equal(fim(IGUAL, b, []), null);
});

test("pedais diferentes: diz-se o que cada volta fez, nunca metros de travagem", () => {
  const so = (a: Partial<LadoCurva>, b: Partial<LadoCurva>) => {
    const c = { ...curva(11, 950, a, 120), b: lado(b) };
    return frases(factos(IGUAL, IGUAL, [c]), T, ",")[0]?.texto;
  };
  const levanta = { pedal: "levanta", travagemM: 1050 } as const;
  const fundo = { pedal: "fundo", travagemM: null, aceleracaoM: null } as const;
  assert.equal(so({}, levanta), "Curva 11: travas onde a outra volta só levanta o pé. Custa 0,12 s.");
  assert.equal(so(levanta, fundo), "Curva 11: levantas o pé onde a outra volta vai a fundo. Custa 0,12 s.");
  assert.equal(so({ ...levanta, travagemM: 1038 }, levanta), "Curva 11: levantas o pé 12 m mais cedo. Custa 0,12 s.");
  // Ao contrário (a outra é que trava) não explica a perda: sozinho não dá frase.
  assert.equal(so(levanta, {}), undefined);
  assert.equal(so({ ...levanta, saidaKmh: 150 }, {}), "Curva 11: levantas o pé onde a outra volta trava e sais 10 km/h mais devagar. Custa 0,12 s.");
  // Sem saber o que uma delas fez, cala-se.
  assert.equal(so({}, { pedal: null, travagemM: null }), undefined);
});

test("resumo pelos tempos oficiais", () => {
  assert.equal(resumo(506, "a volta 4", "a volta 2", R, ","), "A volta 4 foi 0,506 s mais lenta do que a volta 2.");
  assert.equal(resumo(-80, "a volta 4", "a volta 2", R, ","), "A volta 4 foi 0,080 s mais rápida do que a volta 2.");
  assert.match(resumo(0, "a volta 4", "a volta 2", R, ","), /mesmo tempo/);
  // Em pt-BR a data acaba em ponto: a frase não leva dois.
  assert.equal(resumo(2151, "a volta 1", "sua volta de 23 de dez.", br.conta.avancado.resumo as TextosResumo, ","),
    "A volta 1 foi 2,151 s mais lenta do que sua volta de 23 de dez.");
});

test("sem perda clara só com tudo medido; senão diz onde se perde ou onde não se sabe", () => {
  assert.equal(fim(IGUAL, IGUAL, [curva(1, 100, {}, 10)]), "Não há nenhuma perda clara numa curva ou reta.");
  assert.equal(fim(IGUAL, IGUAL, [curva(1, 100, {}, -60), curva(5, 900, {}, -180)]),
    "Não há nenhuma perda clara numa curva ou reta. Onde mais ganhas: curva 5, 0,18 s.");
  // 0,12 s perdidos numa curva em que nenhuma medida passa o limite.
  assert.equal(fim(IGUAL, IGUAL, [curva(1, 100, {}, 60), curva(10, 900, {}, 120)]),
    "Onde mais perdes: curva 10, 0,12 s. Aí nenhuma medida mostra uma diferença clara.");
  // Com frases, só se a perda sem prova for maior do que a da primeira.
  const comFrase = curva(3, 1300, { saidaKmh: 150 }, 90);
  assert.match(fim(IGUAL, IGUAL, [curva(10, 900, {}, 120), comFrase]) ?? "", /^Onde mais perdes: curva 10/);
  assert.equal(fim(IGUAL, IGUAL, [curva(10, 900, {}, 70), comFrase]), null);
  // Uma curva sem telemetria: não se diz que não se perde lá.
  assert.equal(fim(IGUAL, IGUAL, [curva(1, 100, {}, 10), curva(8, 900, {}, null)]),
    "Falta telemetria numa parte da volta (curva 8): aí não se sabe quanto perdes ou ganhas. No resto da volta não há nenhuma perda clara.");
  // Mesmo com frases: a curva 8 pode ser a que mais custa.
  assert.equal(fim(IGUAL, IGUAL, [curva(8, 900, {}, null), comFrase]), "Falta telemetria numa parte da volta (curva 8): aí não se sabe quanto perdes ou ganhas.");
  // A primeira amostra só aos 80 m: esse bocado também não se mediu.
  assert.match(fim(IGUAL.slice(80), IGUAL, [curva(1, 400, {}, 0)]) ?? "", /^Falta telemetria numa parte da volta \(reta da meta\)/);
});

test("as mesmas regras nas quatro línguas, sem marcadores por preencher", async () => {
  for (const lang of ["pt", "br", "es", "en"]) {
    const d = (await import(`../i18n/dictionaries/${lang}.json`, { with: { type: "json" } })).default.conta.avancado as { frases: TextosFrases; resumo: TextosResumo };
    const larga = frases(factos(IGUAL, IGUAL, [curva(14, 950, { semFundoM: 79, entradaKmh: 287 }, 350)]), d.frases, ",")[0].texto;
    for (const x of ["14", "79", "13", "0,35"]) assert.ok(larga.includes(x), `${lang}: ${larga}`);
    const ganho = fecho(analisar(IGUAL, IGUAL, [{ ...curva(1, 1000, {}, -90), com: [{ curva: 2, em: 1150 }] }], 2000), [], d.resumo, ",") ?? "";
    assert.ok(ganho.includes("1+2, 0,09 s."), `${lang}: ${ganho}`);
    for (const x of [larga, ganho]) assert.doesNotMatch(x, /[{}]|undefined|null/);
    const c = { ...curva(11, 950, { saidaKmh: 150 }, 120), b: lado({ pedal: "levanta", travagemM: 1050 }) };
    const [f] = frases(factos(IGUAL, IGUAL, [c]), d.frases, ",");
    const g = fecho(analisar(IGUAL.slice(80), IGUAL, [curva(10, 900, {}, 120)], 2000), [], d.resumo, ",");
    for (const x of [f.texto, g]) assert.doesNotMatch(x ?? "{", /[{}]|undefined|null/);
  }
});
