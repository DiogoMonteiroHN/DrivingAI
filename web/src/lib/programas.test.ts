import assert from "node:assert/strict";
import { test } from "node:test";
import { grelhaMicrosetores } from "./microsetores.ts";
import { PONTOS } from "../../../supabase/functions/_shared/licenca.ts";
import { readFileSync } from "node:fs";
import {
  AVALIADOS, avaliar as avaliarCom, DA_BASE, PONTOS_PROGRAMA, PROGRAMAS, estadoProgramas, type IdPrograma, lerProgramasDaBase, programasParaEngenheiro, proximoPrograma, type SessaoPrograma,
  type VoltaPrograma,
} from "./programas.ts";

const avaliar = (id: IdPrograma, s: SessaoPrograma) => avaliarCom(id, s, grelhaMicrosetores);
/** Volta medida por inteiro (um microssetor com o tempo todo), salvo indicação em contrário. */
const v = (numero: number, tempo_ms: number | null, valida = true, micro?: number[] | null): VoltaPrograma => ({
  numero, tempo_ms, valida, microsetores_ms: micro === undefined ? (tempo_ms ? [tempo_ms] : null) : micro,
});
/** Volta de boxes: a app não manda microssetores. */
const boxes = (numero: number, tempo_ms: number) => v(numero, tempo_ms, true, null);
const sessao = (laps: VoltaPrograma[], id = "s1", created_at = "2026-12-20T10:00:00Z"): SessaoPrograma => ({ id, created_at, pista: "pista:10", jogo: "f1-25", laps });

test("reconhecimento: 3 voltas que contam", () => {
  assert.equal(avaliar("reconhecimento", sessao([v(1, 90_000), v(2, 91_000), v(3, null)])), null);
  assert.deepEqual(avaliar("reconhecimento", sessao([v(1, 90_000), v(2, 91_000), v(4, 92_000), v(5, 93_000, false)])), { tipo: "voltas", n: 3 });
  // Saída das boxes + 1 lançada + entrada: não conta.
  assert.equal(avaliar("reconhecimento", sessao([boxes(1, 110_000), v(2, 90_000), boxes(3, 105_000)])), null);
  // Microssetores que não somam o tempo: não conta.
  assert.equal(avaliar("reconhecimento", sessao([v(1, 90_000, true, [1, 2]), v(2, 90_000), v(3, 90_000)])), null);
});

test("limites: 5 seguidas que contam (números seguidos, sem boxes)", () => {
  const base = [1, 2, 3, 4, 6, 7].map((n) => v(n, 90_000));
  assert.equal(avaliar("limites", sessao(base)), null);
  const comInvalida = [v(1, 90_000), v(2, 90_000, false), v(3, 90_000), v(4, 90_000), v(5, 90_000), v(6, 90_000), v(7, 90_000)];
  assert.deepEqual(avaliar("limites", sessao(comInvalida)), { tipo: "seguidas", de: 3, ate: 7 });
  const comBoxes = [boxes(1, 110_000), v(2, 90_000), v(3, 90_000), v(4, 90_000), boxes(5, 105_000)];
  assert.equal(avaliar("limites", sessao(comBoxes)), null);
});

test("consistência: 5 seguidas a menos de 0,3 s da média; a janela mais regular", () => {
  const fora = [90_000, 90_100, 90_700, 90_200, 90_000].map((t, i) => v(i + 1, t));
  assert.equal(avaliar("consistencia", sessao(fora)), null);
  const tempos = [92_000, 90_000, 90_100, 90_200, 90_050, 90_150, 90_100];
  assert.deepEqual(avaliar("consistencia", sessao(tempos.map((t, i) => v(i + 1, t)))), { tipo: "variacao", de: 3, ate: 7, maxMs: 80 });
  // Exatamente 0,3 s não é "a menos de 0,3 s".
  const limite = [90_000, 90_000, 90_000, 90_000, 91_500].map((t, i) => v(i + 1, t));
  assert.equal(avaliar("consistencia", sessao(limite)), null, "desvio de 1,2 s");
  const justo = [90_300, 89_700, 90_300, 89_700, 90_000].map((t, i) => v(i + 1, t));
  assert.equal(avaliar("consistencia", sessao(justo)), null, "desvio de 0,300 exatos");
});

test("qualificação: a 0,3 s da ideal da grelha da página, com 3 que contam", () => {
  const voltas = [v(1, 100_000, true, [50_000, 50_000]), v(2, 100_400, true, [49_800, 50_600]), v(3, 100_500, true, [50_500, 50_000])];
  // Ideal 49,8 + 50,0 = 99,8; melhor 100,0 → falta 200 ms.
  assert.deepEqual(avaliar("qualificacao", sessao(voltas)), { tipo: "ideal", volta: 1, faltaMs: 200 });
  assert.equal(avaliar("qualificacao", sessao(voltas.slice(0, 2))), null, "só 2");
  const longe = [v(1, 101_000, true, [51_000, 50_000]), v(2, 101_000, true, [50_000, 51_000]), v(3, 102_000, true, [51_000, 51_000])];
  assert.equal(avaliar("qualificacao", sessao(longe)), null, "a 1 s da ideal");
  // Como a grelha: a contagem de microssetores com mais voltas (não a da primeira).
  const mistas = [v(1, 99_000, true, [99_000]), v(2, 100_000, true, [50_000, 50_000]), v(3, 100_000, true, [50_000, 50_000]), v(4, 100_100, true, [50_100, 50_000])];
  assert.deepEqual(avaliar("qualificacao", sessao(mistas)), { tipo: "ideal", volta: 2, faltaMs: 0 });
});

test("simulação: 10 seguidas com tempo, 8 que contam; queda de ritmo sem a saída das boxes", () => {
  const stint = Array.from({ length: 10 }, (_, i) => v(i + 1, 90_000 + i * 100, i !== 4));
  assert.deepEqual(avaliar("simulacao", sessao(stint)), { tipo: "ritmo", de: 1, ate: 10, quedaMs: 700 });
  const poucas = stint.map((x, i) => (i < 3 ? { ...x, valida: false } : x));
  assert.equal(avaliar("simulacao", sessao(poucas)), null);
  assert.equal(avaliar("simulacao", sessao(stint.slice(0, 9))), null);
  // Saída das boxes lenta (110 s) + 10 voltas de 90 s: a queda é 0, não "6,667 s mais rápido".
  const comSaida = [boxes(1, 110_000), ...Array.from({ length: 10 }, (_, i) => v(i + 2, 90_000))];
  assert.deepEqual(avaliar("simulacao", sessao(comSaida)), { tipo: "ritmo", de: 1, ate: 10, quedaMs: 0 });
});

test("estado: feito na primeira sessão que cumpriu; os não medidos ficam por avaliar", () => {
  const tres = [1, 2, 3].map((n) => v(n, 90_000));
  const estados = estadoProgramas([sessao(tres, "s2", "2026-12-20T12:00:00Z"), sessao(tres, "s1", "2026-12-19T12:00:00Z")], grelhaMicrosetores);
  assert.equal(estados.find((e) => e.id === "reconhecimento")!.feito?.sessao, "s1");
  assert.equal(estados.find((e) => e.id === "travagem")!.avaliado, false);
  assert.equal(proximoPrograma(estados), "limites");
  assert.equal(proximoPrograma(estadoProgramas([], grelhaMicrosetores)), "reconhecimento");
  const nomes = { reconhecimento: { nome: "Reconhecimento da pista", objetivo: "3 voltas válidas." } };
  const texto = programasParaEngenheiro(estados, nomes, () => "19/12/2026");
  assert.match(texto, /"Reconhecimento da pista" \(goal: 3 voltas válidas\.\): done on 19\/12\/2026/);
  assert.match(texto, /"travagem" \(goal: —\): not measurable yet/);
});

/** Volta que conta com consumo medido. */
const c = (numero: number, tempo_ms: number, kg: number | null, pct: number | null, composto: number | null = 17): VoltaPrograma => ({
  ...v(numero, tempo_ms), combustivel_kg: kg, desgaste_pct: pct, composto,
});

test("pneus e combustível: 5 seguidas a poupar face às outras da sessão, sem perder mais de 1 s", () => {
  // Base (voltas 1–3): 2,0 kg e 2,0 % por volta. Stint 4–8: 1,8 kg (−10 %) e 2,0 %.
  const base = [1, 2, 3].map((n) => c(n, 90_000, 2.0, 2.0));
  const stint = [4, 5, 6, 7, 8].map((n) => c(n, 90_400, 1.8, 2.0));
  assert.deepEqual(avaliar("pneus", sessao([...base, ...stint])), {
    tipo: "poupanca", de: 4, ate: 8, combustivelPct: 10, desgastePct: null, perdaMs: 400,
  });
  // Os pneus: 1,6 % (−20 %), combustível igual.
  const pneus = [4, 5, 6, 7, 8].map((n) => c(n, 90_200, 2.0, 1.6));
  assert.deepEqual(avaliar("pneus", sessao([...base, ...pneus])), {
    tipo: "poupanca", de: 4, ate: 8, combustivelPct: null, desgastePct: 20, perdaMs: 200,
  });
  // Os dois.
  const ambos = [4, 5, 6, 7, 8].map((n) => c(n, 90_000, 1.8, 1.6));
  assert.deepEqual(avaliar("pneus", sessao([...base, ...ambos])), {
    tipo: "poupanca", de: 4, ate: 8, combustivelPct: 10, desgastePct: 20, perdaMs: 0,
  });
});

test("pneus e combustível: o que não conta", () => {
  // Base depois de uma volta de boxes (não seguida ao stint), para as janelas não a misturarem.
  const base = [10, 11, 12].map((n) => c(n, 90_000, 2.0, 2.0));
  const stint = (t: number, kg: number) => [4, 5, 6, 7, 8].map((n) => c(n, t, kg, 2.0));
  // Poupa pouco (−4 %) ou perde mais de 1 s por volta.
  assert.equal(avaliar("pneus", sessao([...base, ...stint(90_000, 1.92)])), null);
  assert.equal(avaliar("pneus", sessao([...base, ...stint(91_001, 1.5)])), null);
  // Exatamente 1 s e 5 %: conta.
  assert.equal(avaliar("pneus", sessao([...base, ...stint(91_000, 1.9)]))?.tipo, "poupanca");
  // Base com só 2 voltas.
  assert.equal(avaliar("pneus", sessao([...base.slice(0, 2), ...stint(90_000, 1.5)])), null);
  // Voltas antigas (sem consumo): nada.
  assert.equal(avaliar("pneus", sessao([1, 2, 3, 4, 5, 6, 7, 8].map((n) => v(n, 90_000)))), null);
  // Uma volta do stint sem medida, inválida ou de boxes: o stint não conta.
  const furado = stint(90_000, 1.5);
  furado[2] = { ...furado[2], combustivel_kg: null };
  assert.equal(avaliar("pneus", sessao([...base, ...furado])), null);
  const invalida = stint(90_000, 1.5);
  invalida[2] = { ...invalida[2], valida: false };
  assert.equal(avaliar("pneus", sessao([...base, ...invalida])), null);
  // Valores impossíveis (fora dos limites da tabela) contam como sem medida.
  const absurdo = stint(90_000, 1.5);
  absurdo[0] = { ...absurdo[0], combustivel_kg: 50 };
  assert.equal(avaliar("pneus", sessao([...base, ...absurdo])), null);
  // Base a gastar 0: sem percentagem.
  assert.equal(avaliar("pneus", sessao([...[10, 11, 12].map((n) => c(n, 90_000, 0, 0)), ...stint(90_000, 0)])), null);
});

test("pneus e combustível: só compara voltas com o mesmo composto", () => {
  // Corrida a duas fases: macios (3 %) e depois duros (1,5 %), mais leves e mais rápidos.
  const macios = [1, 2, 3, 4, 5].map((n) => c(n, 91_500, 1.6, 3.0, 16));
  const duros = [8, 9, 10, 11, 12].map((n) => c(n, 91_000, 1.6, 1.5, 18));
  assert.equal(avaliar("pneus", sessao([...macios, ...duros])), null);
  // Sem composto (app antiga) também não conta.
  const sem = [1, 2, 3].map((n) => c(n, 90_000, 2.0, 2.0, null));
  const stint = [5, 6, 7, 8, 9].map((n) => c(n, 90_000, 1.5, 2.0, null));
  assert.equal(avaliar("pneus", sessao([...sem, ...stint])), null);
  // Stint com composto misturado: não conta; base com outros compostos não entra.
  const base = [10, 11, 12].map((n) => c(n, 90_000, 2.0, 2.0, 17));
  const misto = [4, 5, 6, 7, 8].map((n) => c(n, 90_000, 1.5, 2.0, n === 6 ? 16 : 17));
  assert.equal(avaliar("pneus", sessao([...base, ...misto])), null);
  const outros = [20, 21, 22].map((n) => c(n, 90_000, 3.0, 2.0, 16));
  const bom = [4, 5, 6, 7, 8].map((n) => c(n, 90_000, 1.9, 2.0, 17));
  assert.deepEqual(avaliar("pneus", sessao([...base, ...outros, ...bom])), {
    tipo: "poupanca", de: 4, ate: 8, combustivelPct: 5, desgastePct: null, perdaMs: 0,
  });
});

test("pneus e combustível: sugere-se depois dos outros 5, só a quem tem consumo medido", () => {
  assert.ok(AVALIADOS.includes("pneus"));
  const feitos = (["reconhecimento", "limites", "consistencia", "qualificacao", "simulacao"] as IdPrograma[]);
  const marca = (estados: ReturnType<typeof estadoProgramas>) => estados.map((e) =>
    feitos.includes(e.id) ? { ...e, feito: { sessao: "s", pista: "p", jogo: "f1-25", quando: "2026-12-20", detalhe: { tipo: "voltas", n: 3 } as const } } : e);
  // Com uma volta com consumo (F1 25): sugere-se.
  const comConsumo = marca(estadoProgramas([sessao([c(1, 90_000, 1.5, null)])], grelhaMicrosetores));
  assert.equal(proximoPrograma(comConsumo), "pneus", "o briefing em pista (e a função SQL)");
  assert.equal(proximoPrograma(comConsumo, AVALIADOS), "pneus", "a página");
  // Sem nenhuma volta com consumo (ex.: ACC): em preparação, não se sugere.
  const semConsumo = marca(estadoProgramas([sessao([v(1, 90_000)], "s1", "2026-12-20T10:00:00Z")], grelhaMicrosetores));
  assert.equal(semConsumo.find((e) => e.id === "pneus")!.avaliado, false);
  assert.equal(proximoPrograma(semConsumo), null);
  assert.equal(proximoPrograma(semConsumo, AVALIADOS), null);
});

test("programas medidos pela base de dados (travagem, setup A/B, chuva)", () => {
  const daBase = lerProgramasDaBase([
    { programa: "travagem", disponivel: true, sessao: "s1", quando: "2026-12-20T10:00:00Z", pista: "pista:5", jogo: "f1-25", detalhe: { curva: 7, ganho_m: 10.0 } },
    { programa: "setupAB", disponivel: true, sessao: null, quando: null, pista: null, jogo: null, detalhe: null },
    { programa: "chuva", disponivel: false, sessao: null, quando: null, pista: null, jogo: null, detalhe: null },
    // Estranhas: id desconhecido; feito sem detalhe válido não conta como feito.
    { programa: "outro", disponivel: true },
  ]);
  assert.equal(daBase.length, 3);
  assert.deepEqual(daBase[0].feito?.detalhe, { tipo: "travagem", curva: 7, ganhoM: 10 });
  assert.equal(daBase[1].avaliado, true);
  assert.equal(daBase[1].feito, null);
  assert.equal(daBase[2].avaliado, false);
  assert.equal(lerProgramasDaBase([{ programa: "travagem", disponivel: true, sessao: "s", quando: "q", pista: "p", jogo: "j", detalhe: { curva: 7, ganho_m: 9 } }])[0].feito, null);
  assert.equal(lerProgramasDaBase([{ programa: "setupAB", disponivel: true, sessao: "s", quando: "q", pista: "p", jogo: "j", detalhe: { item: "Asa!", voltas_a: 3, voltas_b: 3 } }])[0].feito, null);
  assert.deepEqual(lerProgramasDaBase(null), []);
  // Sem o estado da base: em preparação, e não se sugerem.
  const semBase = estadoProgramas([], () => null);
  assert.equal(semBase.find((e) => e.id === "travagem")?.avaliado, false);
  const comBase = estadoProgramas([], () => null, daBase);
  assert.equal(comBase.find((e) => e.id === "travagem")?.feito?.sessao, "s1");
  // Com os 6 primeiros feitos, o próximo seria o setup A/B (travagem feita, chuva sem dados).
  const feitos = comBase.map((e) => (DA_BASE.includes(e.id) ? e : { ...e, avaliado: true, feito: { sessao: "x", pista: "p", jogo: "j", quando: "q", detalhe: { tipo: "voltas" as const, n: 3 } } }));
  assert.equal(proximoPrograma(feitos), "setupAB");
});

test("pontos dos programas: o texto do site diz o que o servidor dá, e a base de dados conhece os 9", () => {
  assert.equal(PONTOS_PROGRAMA, PONTOS.programa_cumprido);
  const sql = readFileSync(new URL("../../../supabase/migrations/20261220035000_pontos_programas.sql", import.meta.url), "utf8");
  for (const p of PROGRAMAS) assert.ok(sql.includes(`'${p}'`), p);
});
