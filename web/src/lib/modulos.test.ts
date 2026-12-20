import { test } from "node:test";
import assert from "node:assert/strict";
import { MODULOS, entradaDoModulo, localizar, modulosVisiveis } from "./modulos.ts";

test("cada caminho encontra o seu módulo e a sua página", () => {
  assert.equal(localizar("/pt/conta/sessoes")?.pagina.id, "sessoes");
  assert.equal(localizar("/en/conta/sessoes/abc-123")?.pagina.id, "sessoes");
  assert.equal(localizar("/br/conta/progresso")?.modulo.id, "sessoes");
  assert.equal(localizar("/es/ligar")?.modulo.id, "pcs");
  assert.equal(localizar("/pt/admin/relatorios/42")?.pagina.id, "relatorios");
});

test("o Hub e as páginas fora dos módulos não têm barra lateral", () => {
  assert.equal(localizar("/pt/conta"), null);
  assert.equal(localizar("/pt/admin/primeiro"), null);
  assert.equal(localizar("/pt"), null);
  // Um prefixo que não acaba numa barra não conta (ex.: /conta/sessoesX).
  assert.equal(localizar("/pt/conta/sessoesX"), null);
});

test("o módulo do Super Admin só aparece a quem é Super Admin", () => {
  assert.ok(!modulosVisiveis(false).some((m) => m.id === "admin"));
  assert.ok(modulosVisiveis(true).some((m) => m.id === "admin"));
});

test("cada módulo tem uma página de entrada que existe", () => {
  for (const m of MODULOS) assert.notEqual(entradaDoModulo(m), null, m.id);
});
