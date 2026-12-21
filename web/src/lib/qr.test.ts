import { test } from "node:test";
import assert from "node:assert/strict";
import { matrizQr, qrSvgDataUri } from "./qr.ts";

// Padrão de localização (7×7) nos três cantos: anel escuro, anel claro, centro 3×3 escuro.
function localizador(m: boolean[][], r0: number, c0: number): boolean {
  for (let r = 0; r < 7; r++) for (let c = 0; c < 7; c++) {
    const anel = r === 0 || r === 6 || c === 0 || c === 6;
    const centro = r >= 2 && r <= 4 && c >= 2 && c <= 4;
    if (m[r0 + r][c0 + c] !== (anel || centro)) return false;
  }
  return true;
}

test("QR de um link de convite: tamanho válido e localizadores nos três cantos", () => {
  const m = matrizQr("https://lapsmate.com/pt/registo/abcd123456?utm_source=convite&utm_medium=partilha");
  const n = m.length;
  assert.ok(n >= 21 && (n - 17) % 4 === 0, `tamanho ${n}`);
  assert.ok(localizador(m, 0, 0) && localizador(m, 0, n - 7) && localizador(m, n - 7, 0));
});

test("o mesmo texto dá sempre o mesmo QR; textos inválidos são recusados", () => {
  assert.equal(qrSvgDataUri("https://lapsmate.com/pt"), qrSvgDataUri("https://lapsmate.com/pt"));
  assert.ok(qrSvgDataUri("https://lapsmate.com/pt").startsWith("data:image/svg+xml;base64,"));
  assert.throws(() => matrizQr(""));
  assert.throws(() => matrizQr("x".repeat(501)));
  assert.throws(() => qrSvgDataUri("https://lapsmate.com/pt", "red\"/><script>"));
});
