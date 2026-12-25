import assert from "node:assert/strict";
import { test } from "node:test";
import { guardarRascunho, juntarRascunhos, tirarRascunho } from "./debrief-rascunho.ts";

test("o rascunho guarda-se por sessão, tira-se uma só vez, e sem armazenamento nada falha", () => {
  const janela = globalThis as { sessionStorage?: unknown };
  // O armazenamento do browser, a fingir.
  const guardado = new Map<string, string>();
  const antes = Object.getOwnPropertyDescriptor(globalThis, "sessionStorage");
  const por = (value: unknown) => Object.defineProperty(janela, "sessionStorage", { value, configurable: true, writable: true });
  try {
    por({ getItem: (k: string) => guardado.get(k) ?? null, setItem: (k: string, v: string) => void guardado.set(k, v), removeItem: (k: string) => void guardado.delete(k) });
    guardarRascunho("a", "A traseira fugia.");
    assert.equal(tirarRascunho("b"), "", "é de outra sessão");
    assert.equal(tirarRascunho("a"), "A traseira fugia.");
    assert.equal(tirarRascunho("a"), "");
    guardarRascunho("a", "Meia frase");
    guardarRascunho("a", "  ");
    assert.equal(guardado.size, 0, "caixa vazia: não fica o texto antigo");
    por({ getItem: () => { throw new Error("SecurityError"); }, setItem: () => { throw new Error("QuotaExceededError"); }, removeItem: () => {} });
    guardarRascunho("a", "x");
    assert.equal(tirarRascunho("a"), "");
  } finally {
    if (antes) Object.defineProperty(globalThis, "sessionStorage", antes);
    else delete janela.sessionStorage;
  }
});

test("juntar o que ficou por enviar: por ordem e sem repetir", () => {
  assert.equal(juntarRascunhos("", "Escrito antes", "Escrito a meio "), "Escrito antes\nEscrito a meio");
  assert.equal(juntarRascunhos("Escrito antes, e mais", "Escrito antes", ""), "Escrito antes, e mais");
  assert.equal(juntarRascunhos("", " ", ""), "");
});
