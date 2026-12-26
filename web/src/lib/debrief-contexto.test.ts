import assert from "node:assert/strict";
import { test } from "node:test";
import type { SupabaseClient } from "@supabase/supabase-js";
import { contextoSessao, instrucoes, type MedidaCurva, type SessaoDebrief, travagemDuvidosa } from "./debrief.ts";
import { lerSessaoDebrief, montarContexto } from "./debrief-contexto.ts";
import { dicionario, equipaCrua, frases, leiturasMonza, monza } from "./equipa-exemplo.ts";
import { lerLeiturasEquipa } from "./equipa-factos-dados.ts";
import { grelhaMicrosetores } from "./microsetores.ts";

type Resposta = { data?: unknown; error?: unknown };
type Pedido = { tabela: string; campos: string; filtros: Record<string, unknown> };
/** Um Supabase falso: responde por tabela (e pelos campos pedidos) e guarda os filtros. */
function falso(responder: (p: Pedido) => Resposta) {
  const pedidos: Pedido[] = [];
  const from = (tabela: string) => {
    const p: Pedido = { tabela, campos: "", filtros: {} };
    pedidos.push(p);
    const q: Record<string, unknown> = {};
    for (const m of ["neq", "not", "order", "limit", "maybeSingle"]) q[m] = () => q;
    q.select = (c: string) => { p.campos = c; return q; };
    q.eq = (k: string, v: unknown) => { p.filtros[k] = v; return q; };
    q.then = (ok: (r: Resposta) => unknown, mal: (e: unknown) => unknown) =>
      Promise.resolve().then(() => ({ data: null, error: null, ...responder(p) })).then(ok, mal);
    return q;
  };
  return { supabase: { from } as unknown as SupabaseClient, pedidos };
}
const respostas = (p: Pedido): Resposta => {
  if (p.tabela === "sessao_equipa") return { data: { resumo: equipaCrua } };
  if (p.tabela === "session_summaries") return { data: leiturasMonza.resumo };
  if (p.campos.includes("lap_consumo")) return { data: leiturasMonza.consumo!.map(({ numero, ...c }) => ({ numero, lap_consumo: c })) };
  if (p.campos.includes("lap_setups")) return { data: leiturasMonza.setups!.map(({ numero, setup }) => ({ numero, lap_setups: [{ setup }] })) };
  return { data: [] };
};
const dep = {
  programas: async () => "Training programmes: x",
  frases: async () => frases("pt-PT"),
  campos: dicionario("pt").biblioteca.nomesValores as Record<string, string>,
};
/** O contexto que o debrief escrito já recebia, sem a equipa. */
const deAntes = (s: SessaoDebrief) => {
  const laps = s.laps.map((v) => ({ ...v, anulada_m: null }));
  return contextoSessao({ ...s, laps }, "Monza", [], grelhaMicrosetores(laps));
};

test("as leituras da equipa: tudo da própria sessão e do próprio piloto", async () => {
  const { supabase, pedidos } = falso(respostas);
  assert.deepEqual(await lerLeiturasEquipa(supabase, "eu", "s1"), leiturasMonza);
  for (const p of pedidos) {
    assert.equal(p.filtros.session_id, "s1", p.tabela);
    if (p.tabela !== "sessao_equipa") assert.equal(p.filtros.user_id, "eu", p.tabela);
  }
});

test("os extras da sessão: há, não há, ou não se conseguiu ler (servidor sem a tabela)", async () => {
  const com = (r: Resposta) => falso((p) => (p.tabela === "lap_extras" ? r : respostas(p))).supabase;
  assert.equal((await lerLeiturasEquipa(com({ data: [{ numero: 1 }] }), "eu", "s1")).extras, true);
  assert.equal((await lerLeiturasEquipa(com({ data: [] }), "eu", "s1")).extras, false);
  // O maior dano da asa da frente, dos dois lados, no início e no fim das voltas.
  const comAsa = await lerLeiturasEquipa(com({ data: [{ numero: 1, a: 0, b: 0, c: 3, d: null }, { numero: 2, a: 3, b: 0, c: 3, d: 25 }] }), "eu", "s1");
  assert.deepEqual([comAsa.extras, comAsa.asaFrente], [true, { danoPct: 25, ate: 2 }]);
  assert.equal((await lerLeiturasEquipa(com({ data: [{ numero: 1, a: null }] }), "eu", "s1")).asaFrente, null);
  assert.equal((await lerLeiturasEquipa(com({ error: { code: "PGRST205" } }), "eu", "s1")).extras, undefined);
});

test("contexto de Monza: o que já tinha, os factos da equipa e os programas", async () => {
  const { supabase } = falso(respostas);
  const r = await montarContexto(supabase, "eu", "s1", monza, dep);
  assert.equal(r.pista, "Monza");
  assert.ok(r.contexto.startsWith(`${deAntes(monza)}\n\nTeam facts`), "o contexto de antes mudou");
  assert.ok(r.contexto.endsWith("\n\nTraining programmes: x"));
  assert.equal(r.equipa.factos.length > 8, true);
  assert.match(r.contexto, /Best valid lap: lap 13, 1:24\.000\./);
});

test("os dados do carro que ainda não chegaram: nem o debrief escrito nem a conversa dizem que não foram medidos", async () => {
  const dias = (n: number) => new Date(Date.now() - n * 24 * 3600 * 1000).toISOString();
  // Uma sessão sem consumo: os pneus e a energia ficariam "sem dados".
  const ler = async (s: Partial<SessaoDebrief>, extras: Resposta = { data: [] }) => {
    const { supabase } = falso((p) => (p.tabela === "lap_extras" ? extras : p.campos.includes("lap_consumo") ? { data: [] } : respostas(p)));
    return montarContexto(supabase, "eu", "s1", { ...monza, jogo: "f1-25", tipo_sessao: "treino", ...s }, dep);
  };
  const aEspera = await ler({ created_at: dias(1) });
  assert.deepEqual([aEspera.aChegar, aEspera.leituras.extras], [true, undefined]);
  assert.match(aEspera.contexto, /still be on its way from the driver's PC: say you do not have it yet, never that it was not measured/);
  assert.equal(aEspera.equipa.semDados.some((id) => id === "pneus" || id === "energia"), false);
  // Já passou o tempo que a app guarda, é outro jogo, já chegaram, ou não se conseguiu ler: tudo como antes.
  const passou = await ler({ created_at: dias(15) });
  assert.deepEqual([passou.aChegar, passou.leituras.extras], [false, false]);
  assert.ok(["pneus", "energia"].every((id) => (passou.equipa.semDados as string[]).includes(id)));
  for (const r of [passou, await ler({ created_at: dias(1), jogo: "acc" }), await ler({ created_at: dias(1) }, { data: [{ numero: 1 }] }), await ler({ created_at: dias(1) }, { error: {} })]) {
    assert.equal(r.aChegar, false);
    assert.doesNotMatch(r.contexto, /on its way/);
  }
});

test("se as leituras da equipa falharem, o debrief continua", async () => {
  const semVoltas: SessaoDebrief = { ...monza, condicoes: null, laps: [] };
  for (const mau of [() => ({ error: { message: "x" } }), () => { throw new Error("rede"); }]) {
    const { supabase } = falso((p) => (p.tabela === "debrief_decisoes" || p.campos.includes("anulada_m") ? { data: [] } : mau()));
    const r = await montarContexto(supabase, "eu", "s1", semVoltas, dep);
    // Sem factos, o texto é igual ao de sempre: nem uma linha sobre a equipa.
    assert.equal(r.contexto, `${deAntes(semVoltas)}\n\nTraining programmes: x`);
    const m = await montarContexto(supabase, "eu", "s1", monza, dep);
    assert.match(m.contexto, /performance: best valid lap 13/);
    assert.doesNotMatch(m.contexto, /No data recorded|Nothing to report/);
  }
});

test("a sessão só se lê se for do piloto", async () => {
  const { supabase, pedidos } = falso(() => ({ data: null }));
  assert.equal(await lerSessaoDebrief(supabase, "eu", "s1"), null);
  assert.deepEqual(pedidos[0].filtros, { id: "s1", user_id: "eu" });
  assert.equal(await lerSessaoDebrief(falso(() => ({ error: {} })).supabase, "eu", "s1"), null);
});

test("travagem duvidosa: a da curva 1 na melhor volta não se dá como certa, nem se diz que está errada", () => {
  const t = deAntes(monza);
  assert.doesNotMatch(t, /960/);
  assert.match(t, /^T1 \| -20 \| — \| 71 \| 1016$/m);
  assert.match(t, /^T4 \| 50 \| 2027 \| 113 \| 2235$/m);
  assert.match(t, /Braking point of the best lap at T1: it does not match most other laps while the rest of the turn does, so it may be a bad reading/);
  assert.doesNotMatch(t, /reading is wrong/);
});

test("travagem duvidosa: só quando está muito longe das outras e o resto da curva é igual", () => {
  const m = (travagem_m: number | null, vmin_kmh: number | null = 70, aceleracao_m: number | null = 1015): MedidaCurva => ({ curva: 1, travagem_m, vmin_kmh, aceleracao_m, delta_ms: 0 });
  const outras = [790, 795, 800, 805].map((x) => m(x));
  assert.equal(travagemDuvidosa(m(951), outras), true);
  assert.equal(travagemDuvidosa(m(951, null, null), outras), true, "sem mais medidas, na dúvida não se dá");
  assert.equal(travagemDuvidosa(m(951), outras.slice(0, 2)), false, "com duas voltas não há com que comparar");
  assert.equal(travagemDuvidosa(m(870), outras), false, "travar 70 m mais tarde do que o costume pode ser verdade");
  assert.equal(travagemDuvidosa(m(951, 95), outras), false, "chegou a outra velocidade: foi mesmo outra curva");
  assert.equal(travagemDuvidosa(m(951, 70, 1100), outras), false, "acelerou noutro sítio");
  assert.equal(travagemDuvidosa(m(951), [700, 790, 880, 960].map((x) => m(x))), false, "quem varia muito não perde a medida");
  assert.equal(travagemDuvidosa(m(null), outras), false);
});

test("instruções: a equipa só se cita com dados, em cada língua", () => {
  for (const [l, exemplo] of [["pt-PT", "o dos pneus viu"], ["pt-BR", "o cara dos pneus"], ["es-ES", "el de los neumáticos"], ["en-GB", "your tyre engineer"]] as const) {
    const t = instrucoes(l);
    assert.ok(t.includes(exemplo), l);
    assert.match(t, /never an opinion, a cause or a number that is not there/);
    assert.match(t, /Without that section, do not mention the specialists/);
  }
});
