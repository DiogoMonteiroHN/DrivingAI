import assert from "node:assert/strict";
import { test } from "node:test";
import { documentoDaConversa, paginaDaConversa } from "./conversa-pagina.ts";

const SESSAO = "/pt/conta/sessoes/00000000-0000-4000-8000-000000000001";
const pagina = (c: string) => paginaDaConversa(new URL(c, "https://exemplo.test"));

test("só a página de uma sessão, com falar=1", () => {
  assert.equal(pagina(`${SESSAO}?falar=1`), true);
  assert.equal(pagina(`${SESSAO}/?x=2&falar=1#debrief-conversa`), true);
  for (const c of [
    SESSAO, `${SESSAO}?falar=0`, `${SESSAO}?falar`, `${SESSAO}/debrief/conversa?falar=1`, "/pt?falar=1",
    "/pt/conta/sessoes?falar=1", "/pt/conta/sessoes/abc?falar=1", "/admin/conta/sessoes/00000000-0000-4000-8000-000000000001?falar=1",
    `/x${SESSAO}?falar=1`,
  ]) assert.equal(pagina(c), false, c);
});

test("o documento só serve se foi ele a carregar com falar=1", () => {
  const com = (...nomes: string[]) => ({ getEntriesByType: () => nomes.map((name) => ({ name })) as unknown as PerformanceEntryList });
  assert.equal(documentoDaConversa(com(`https://exemplo.test${SESSAO}?falar=1#debrief-conversa`)), true);
  // Entrou pela lista das sessões e navegou por dentro do site.
  assert.equal(documentoDaConversa(com("https://exemplo.test/pt/conta/sessoes")), false);
  assert.equal(documentoDaConversa(com("não é um endereço")), false);
  // Sem a medida: não se recarrega (seria sem fim).
  assert.equal(documentoDaConversa(com()), true);
});
