import assert from "node:assert/strict";
import { test } from "node:test";
import { partirTexto, pcmParaWav } from "./voz-debrief.ts";

test("partirTexto: frases inteiras até ao máximo", () => {
  assert.deepEqual(partirTexto("  "), []);
  assert.deepEqual(partirTexto("Olá. Tudo bem?"), ["Olá. Tudo bem?"]);
  assert.deepEqual(partirTexto("Primeira frase. Segunda frase. Terceira.", 20), ["Primeira frase.", "Segunda frase.", "Terceira."]);
  // Frase maior do que o máximo: parte por palavras.
  assert.deepEqual(partirTexto("um dois três quatro", 9), ["um dois", "três", "quatro"]);
  // Palavra gigante: corta a meio.
  assert.deepEqual(partirTexto("abcdefghij", 4), ["abcd", "efgh", "ij"]);
  // Nunca passa do máximo e não perde texto.
  const longo = "A curva 6 foi onde perdeste mais tempo, quase três décimas por volta. ".repeat(20);
  const p = partirTexto(longo);
  assert.ok(p.every((x) => x.length <= 400)); // por palavras cabe nos 1 000 da função voz
  assert.equal(p.join(" "), longo.trim());
});

test("partirTexto: decimais e invisíveis", () => {
  assert.deepEqual(partirTexto("You lost 0.3 s in turn 6. Brake 1.5 m later.", 30), ["You lost 0.3 s in turn 6.", "Brake 1.5 m later."]);
  assert.deepEqual(partirTexto("Curva\u200b 6:\u200e 0,3 s."), ["Curva 6: 0,3 s."]);
});

test("pcmParaWav: cabeçalho certo e dados juntos", () => {
  const wav = pcmParaWav([new Uint8Array([1, 2]), new Uint8Array([3, 4, 5, 6])]);
  const v = new DataView(wav.buffer);
  assert.equal(wav.byteLength, 50);
  assert.equal(new TextDecoder().decode(wav.slice(0, 4)), "RIFF");
  assert.equal(v.getUint32(4, true), 42);
  assert.equal(new TextDecoder().decode(wav.slice(8, 16)), "WAVEfmt ");
  assert.equal(v.getUint32(24, true), 24000);
  assert.equal(v.getUint32(40, true), 6);
  assert.deepEqual([...wav.slice(44)], [1, 2, 3, 4, 5, 6]);
});
