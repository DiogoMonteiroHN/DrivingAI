// node --experimental-strip-types --test web/src/lib/inicio-pista.test.ts
// Forma sintética (não é uma pista real): serve só para testar as contas.
import { test } from "node:test";
import assert from "node:assert/strict";
import { caminhoSvg } from "./inicio-pista.ts";

type P = [number, number];
// Retângulo de ~2 km × 1 km perto de Spa, com vários pontos por lado.
const ret: P[] = [];
for (let i = 0; i < 10; i++) ret.push([5.96 + i * 0.0028, 50.44]);
for (let i = 0; i < 5; i++) ret.push([5.988, 50.44 + i * 0.0018]);
for (let i = 0; i < 10; i++) ret.push([5.988 - i * 0.0028, 50.449]);
for (let i = 0; i < 5; i++) ret.push([5.96, 50.449 - i * 0.0018]);

const pontos = (d: string) => [...d.matchAll(/[ML]([\d.]+) ([\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])]);

test("cabe na caixa com a margem, centrado e sem deformar", () => {
  const d = caminhoSvg(ret, 200, 1000, 40);
  assert.ok(d && d.startsWith("M") && d.endsWith("Z"));
  const p = pontos(d!);
  assert.equal(p.length, 200);
  const xs = p.map((q) => q[0]);
  const ys = p.map((q) => q[1]);
  assert.ok(Math.min(...xs) >= 39.9 && Math.max(...xs) <= 960.1);
  // O lado maior ocupa a caixa toda (menos a margem); o menor fica centrado.
  assert.ok(Math.abs(Math.max(...xs) - Math.min(...xs) - 920) < 1);
  const meioY = (Math.min(...ys) + Math.max(...ys)) / 2;
  assert.ok(Math.abs(meioY - 500) < 1);
  const razao = (Math.max(...xs) - Math.min(...xs)) / (Math.max(...ys) - Math.min(...ys));
  assert.ok(razao > 1.7 && razao < 2.3, `razão ${razao}`);
});

test("traçados que não servem dão null", () => {
  assert.equal(caminhoSvg([[0, 0], [1, 1]]), null);
  assert.equal(caminhoSvg([[5, 50], [5, 50], [5, 50]]), null);
});
