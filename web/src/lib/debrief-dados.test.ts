import assert from "node:assert/strict";
import { test } from "node:test";
import type { SupabaseClient } from "@supabase/supabase-js";
import { lerDebrief, MAX_LIDAS } from "./debrief-dados.ts";

type Linha = Record<string, unknown> & { id: number };
/** Uma base de dados falsa com `linhas`: respeita a ordem, o limite e as colunas que tem. */
function base(linhas: Linha[], op: { colunas?: string[]; erro?: { code: string }; erroDecisoes?: { code: string } } = {}) {
  const pedidos: string[] = [];
  const from = (tabela: string) => {
    let colunas: string[] = [];
    let desc = false;
    let limite = Infinity;
    const q = {
      select(c: string) { colunas = c.split(",").map((x) => x.trim()); pedidos.push(`${tabela}: ${c}`); return q; },
      eq(k: string, v: string) { assert.deepEqual([k, v], ["session_id", "s1"]); return q; },
      order(k: string, o?: { ascending?: boolean }) { assert.equal(k, "id"); desc = o?.ascending === false; return q; },
      limit(n: number) { limite = n; return q; },
      then(ok: (r: unknown) => unknown) {
        if (tabela === "debrief_decisoes") return Promise.resolve({ data: [{ tipo: "nota", texto: "x" }], error: op.erroDecisoes ?? null }).then(ok);
        if (op.erro) return Promise.resolve({ data: null, error: op.erro }).then(ok);
        if (op.colunas && colunas.some((c) => !op.colunas!.includes(c))) return Promise.resolve({ data: null, error: { code: "42703" } }).then(ok);
        const data = [...linhas].sort((a, b) => (desc ? b.id - a.id : a.id - b.id)).slice(0, limite)
          .map((l) => Object.fromEntries(colunas.map((c) => [c, l[c]])));
        return Promise.resolve({ data, error: null }).then(ok);
      },
    };
    return q;
  };
  return { supabase: { from } as unknown as SupabaseClient, pedidos };
}
const escrita = (id: number): Linha => ({ id, papel: id % 2 ? "engenheiro" : "piloto", texto: `m${id}`, origem: "texto", especialista: null });

test("as 100 mais recentes, da mais antiga para a mais nova", async () => {
  const r = await lerDebrief(base(Array.from({ length: 130 }, (_, i) => escrita(i + 1))).supabase, "s1");
  assert.equal(r?.mensagens.length, MAX_LIDAS);
  assert.deepEqual([r?.mensagens[0].texto, r?.mensagens.at(-1)?.texto], ["m31", "m130"]);
  assert.deepEqual(r?.decisoes, [{ tipo: "nota", texto: "x" }]);
});

test("o que foi dito por voz diz quem o disse; o escrito fica como era", async () => {
  const r = await lerDebrief(base([
    escrita(1),
    { id: 2, papel: "engenheiro", texto: "a", origem: "voz", especialista: "pneus" },
    { id: 3, papel: "piloto", texto: "b", origem: "voz", especialista: null },
    { id: 4, papel: "engenheiro", texto: "c", origem: "voz", especialista: "quem?" },
  ]).supabase, "s1");
  assert.deepEqual(r?.mensagens, [
    { id: 1, papel: "engenheiro", texto: "m1" },
    { id: 2, papel: "engenheiro", texto: "a", origem: "voz", especialista: "pneus" },
    { id: 3, papel: "piloto", texto: "b", origem: "voz", especialista: null },
    { id: 4, papel: "engenheiro", texto: "c", origem: "voz", especialista: null },
  ]);
});

test("antes da migração 059000 (sem as colunas novas) o debrief lê-se como sempre", async () => {
  const b = base([escrita(1), escrita(2)], { colunas: ["id", "papel", "texto"] });
  assert.deepEqual((await lerDebrief(b.supabase, "s1"))?.mensagens, [{ id: 1, papel: "engenheiro", texto: "m1" }, { id: 2, papel: "piloto", texto: "m2" }]);
  assert.deepEqual(b.pedidos.filter((p) => p.startsWith("debrief_mensagens")), [
    "debrief_mensagens: id, papel, texto, origem, especialista", "debrief_mensagens: id, papel, texto",
  ]);
});

test("outro erro não se esconde nem se repete", async () => {
  const b = base([], { erro: { code: "42501" } });
  assert.equal(await lerDebrief(b.supabase, "s1"), null);
  assert.equal(b.pedidos.filter((p) => p.startsWith("debrief_mensagens")).length, 1);
  assert.equal(await lerDebrief(base([], { erroDecisoes: { code: "57014" } }).supabase, "s1"), null);
});
