import assert from "node:assert/strict";
import { test } from "node:test";
import { avaliar, estadoProgramas, programasParaEngenheiro, proximoPrograma, type SessaoPrograma, type VoltaPrograma } from "./programas.ts";

const v = (numero: number, tempo_ms: number | null, valida = true, micro: number[] | null = null): VoltaPrograma => ({ numero, tempo_ms, valida, microsetores_ms: micro });
const sessao = (laps: VoltaPrograma[], id = "s1", created_at = "2026-12-20T10:00:00Z"): SessaoPrograma => ({ id, created_at, pista: "pista:10", jogo: "f1-25", laps });

test("reconhecimento: 3 voltas válidas com tempo", () => {
  assert.equal(avaliar("reconhecimento", sessao([v(1, 90_000), v(2, 91_000), v(3, null)])), null);
  assert.deepEqual(avaliar("reconhecimento", sessao([v(1, 90_000), v(2, 91_000), v(4, 92_000), v(5, 93_000, false)])), { tipo: "voltas", n: 3 });
});

test("limites: 5 válidas seguidas (números seguidos, sem buracos)", () => {
  const base = [1, 2, 3, 4, 6, 7].map((n) => v(n, 90_000));
  assert.equal(avaliar("limites", sessao(base)), null);
  const comInvalida = [v(1, 90_000), v(2, 90_000, false), v(3, 90_000), v(4, 90_000), v(5, 90_000), v(6, 90_000), v(7, 90_000)];
  assert.deepEqual(avaliar("limites", sessao(comInvalida)), { tipo: "seguidas", de: 3, ate: 7 });
});

test("consistência: 5 seguidas a ±0,3 s da média; escolhe a janela mais regular", () => {
  const fora = [90_000, 90_100, 90_700, 90_200, 90_000].map((t, i) => v(i + 1, t));
  assert.equal(avaliar("consistencia", sessao(fora)), null);
  const tempos = [92_000, 90_000, 90_100, 90_200, 90_050, 90_150, 90_100];
  assert.deepEqual(avaliar("consistencia", sessao(tempos.map((t, i) => v(i + 1, t)))), { tipo: "variacao", de: 3, ate: 7, maxMs: 80 });
});

test("qualificação: melhor volta a 0,3 s da ideal, com 3 válidas medidas", () => {
  const voltas = [v(1, 100_000, true, [50_000, 50_000]), v(2, 100_400, true, [49_800, 50_600]), v(3, 100_500, true, [50_500, 50_000])];
  // Ideal 49,8 + 50,0 = 99,8; melhor 100,0 → falta 200 ms.
  assert.deepEqual(avaliar("qualificacao", sessao(voltas)), { tipo: "ideal", volta: 1, faltaMs: 200 });
  assert.equal(avaliar("qualificacao", sessao(voltas.slice(0, 2))), null, "só 2 válidas");
  const longe = [v(1, 101_000, true, [51_000, 50_000]), v(2, 101_000, true, [50_000, 51_000]), v(3, 102_000, true, [51_000, 51_000])];
  assert.equal(avaliar("qualificacao", sessao(longe)), null, "a 1 s da ideal");
  const somaErrada = [v(1, 100_000, true, [1, 2]), v(2, 100_000, true, [1, 2]), v(3, 100_000, true, [1, 2])];
  assert.equal(avaliar("qualificacao", sessao(somaErrada)), null, "microssetores que não somam a volta");
});

test("simulação: 10 seguidas com tempo, 8 válidas; queda de ritmo", () => {
  const stint = Array.from({ length: 10 }, (_, i) => v(i + 1, 90_000 + i * 100, i !== 4));
  assert.deepEqual(avaliar("simulacao", sessao(stint)), { tipo: "ritmo", de: 1, ate: 10, quedaMs: 700 });
  const poucas = stint.map((x, i) => (i < 3 ? { ...x, valida: false } : x));
  assert.equal(avaliar("simulacao", sessao(poucas)), null);
  assert.equal(avaliar("simulacao", sessao(stint.slice(0, 9))), null);
});

test("estado: feito na primeira sessão que cumpriu; os não medidos ficam por avaliar", () => {
  const tres = [1, 2, 3].map((n) => v(n, 90_000));
  const estados = estadoProgramas([sessao(tres, "s2", "2026-12-20T12:00:00Z"), sessao(tres, "s1", "2026-12-19T12:00:00Z")]);
  const rec = estados.find((e) => e.id === "reconhecimento")!;
  assert.equal(rec.feito?.sessao, "s1");
  assert.equal(estados.find((e) => e.id === "travagem")!.avaliado, false);
  assert.equal(proximoPrograma(estados), "limites");
  assert.equal(proximoPrograma(estadoProgramas([])), "reconhecimento");
  assert.match(programasParaEngenheiro(estados), /Track recognition: 3 valid laps: done on 2026-12-19/);
  assert.match(programasParaEngenheiro(estados), /Braking calibration \(not measurable yet\): not available/);
});
