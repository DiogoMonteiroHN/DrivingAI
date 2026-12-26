import assert from "node:assert/strict";
import { test } from "node:test";
import type { SupabaseClient } from "@supabase/supabase-js";
import { CARRO_NA_IA_DESDE } from "../legal/tipos.ts";
import { doCarro } from "./carro-factos.ts";
import { montarConversa } from "./chamada-valores.ts";
import { curvasMedidas } from "./curva-ganhar.ts";
import { contextoSessao, instrucoes, type MedidaCurva, type SessaoDebrief, travagemDuvidosa } from "./debrief.ts";
import { type ContextoDebrief, type DependenciasContexto, lerSessaoDebrief, type MemoriaRetas, montarContexto } from "./debrief-contexto.ts";
import { corridaExemplo, dicionario, equipaCrua, ficheiroExemplo, frases, leiturasExemplo, leiturasMonza, monza } from "./equipa-exemplo.ts";
import { type DadosEquipa, factosEquipa, type LeiturasEquipa, naParagem, voltasLimpas } from "./equipa-factos.ts";
import { lerLeiturasEquipa } from "./equipa-factos-dados.ts";
import { lerExtrasDescomprimidos } from "./extras-formato.ts";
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
/** Uma versão inventada dos textos, em que se diz que os dados do carro vão para a IA. */
const VERSAO = "2030-01-01";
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
/** O contexto que o debrief escrito já recebia, sem a equipa. As curvas são as mesmas da equipa e da voz; `leituras`:
 *  as que se conseguiram fazer (o consumo diz quais são as voltas limpas). */
const deAntes = (s: SessaoDebrief, leituras: Partial<LeiturasEquipa> = leiturasMonza) => {
  const laps = s.laps.map((v) => ({ ...v, anulada_m: null }));
  const { factos } = factosEquipa({ jogo: s.jogo, tipo_sessao: s.tipo_sessao, condicoes: s.condicoes, voltas: laps, frases: {}, ...leituras } as DadosEquipa);
  return contextoSessao({ ...s, laps }, "Monza", [], grelhaMicrosetores(laps), curvasMedidas(laps, voltasLimpas(leituras.consumo, laps, factos), naParagem(factos)));
};

test("as leituras da equipa: tudo da própria sessão e do próprio piloto", async () => {
  // Com o interruptor dos dados do carro fechado e aberto.
  for (const desde of [null, VERSAO]) {
    const { supabase, pedidos } = falso(respostas);
    assert.deepEqual(await lerLeiturasEquipa(supabase, "eu", "s1", desde), leiturasMonza);
    // O que o piloto aceitou não é de nenhuma sessão: é o perfil dele, e o de mais ninguém.
    const [perfil, resto] = [pedidos.filter((p) => p.tabela === "profiles"), pedidos.filter((p) => p.tabela !== "profiles")];
    assert.deepEqual(perfil.map((p) => [p.campos, p.filtros]), desde === null ? [] : [["termos_versao", { id: "eu" }]]);
    assert.ok(resto.length >= 5);
    for (const p of resto) {
      assert.equal(p.filtros.session_id, "s1", p.tabela);
      if (p.tabela !== "sessao_equipa") assert.equal(p.filtros.user_id, "eu", p.tabela);
    }
  }
});

test("os extras da sessão: há, não há, ou não se conseguiu ler (servidor sem a tabela)", async () => {
  const com = (r: Resposta) => falso((p) => (p.tabela === "lap_extras" ? r : respostas(p))).supabase;
  assert.equal((await lerLeiturasEquipa(com({ data: [{ numero: 1, carro: { boxes: false } }] }), "eu", "s1")).extras, true);
  assert.equal((await lerLeiturasEquipa(com({ data: [] }), "eu", "s1")).extras, false);
  // O maior dano da asa da frente, dos dois lados, no início e no fim das voltas.
  const comAsa = await lerLeiturasEquipa(com({ data: [
    { numero: 1, carro: { boxes: false, ini: { asa_fe: 0, asa_fd: 0 }, fim: { asa_fe: 3 } } }, { numero: 2, carro: { boxes: false, ini: { asa_fe: 3 }, fim: { asa_fe: 3, asa_fd: 25 } } },
  ] }), "eu", "s1");
  assert.deepEqual([comAsa.extras, comAsa.asaFrente], [true, { danoPct: 25, ate: 2 }]);
  assert.equal((await lerLeiturasEquipa(com({ data: [{ numero: 1, carro: { boxes: false, rpm_max: 11_000 } }] }), "eu", "s1")).asaFrente, null);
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
  for (const r of [passou, await ler({ created_at: dias(1), jogo: "acc" }), await ler({ created_at: dias(1) }, { data: [{ numero: 1, carro: { boxes: false } }] }), await ler({ created_at: dias(1) }, { error: {} })]) {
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
    assert.equal(r.contexto, `${deAntes(semVoltas, {})}\n\nTraining programmes: x`);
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
  assert.match(t, /^T1 \| 170 \| — \| 71 \| 1016$/m);
  assert.match(t, /^T4 \| 10 \| 2027 \| 113 \| 2235$/m);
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

// ---- O carro na IA ------------------------------------------------------------------------------

/** A corrida inventada como a base de dados a devolve; `termos` é o que o piloto aceitou. */
const comCarro = (termos: Resposta = { data: { termos_versao: VERSAO } }) => falso((p) => {
  if (p.tabela === "profiles") return termos;
  if (p.tabela === "lap_extras") return { data: leiturasExemplo.linhasCarro };
  // A meteorologia calada: sabe-se que não choveu.
  if (p.tabela === "sessao_equipa") return { data: { resumo: { especialistas: leiturasExemplo.equipa } } };
  if (p.tabela === "session_summaries") return { data: leiturasExemplo.resumo };
  if (p.campos.includes("lap_consumo")) return { data: leiturasExemplo.consumo!.map(({ numero, ...c }) => ({ numero, lap_consumo: c })) };
  if (p.campos.includes("lap_setups")) return { data: leiturasExemplo.setups!.map(({ numero, setup }) => ({ numero, lap_setups: [{ setup }] })) };
  return { data: [] };
});
type Extras = NonNullable<DependenciasContexto["extras"]>;
const lerFicheiro: Extras = async (_, v) => ficheiroExemplo(v.numero, v.tempo_ms);
const montar = (extras?: Extras, desde: string | null = VERSAO, base = comCarro(), prazo?: number) =>
  montarContexto(base.supabase, "eu", "s1", corridaExemplo, { ...dep, extras }, { desde, prazo });
const chaves = (r: ContextoDebrief) => r.equipa.factos.filter(doCarro).map((f) => f.chave);
/** O que a conversa por voz levava deste contexto. */
const voz = (contexto: ContextoDebrief) => {
  const d = dicionario("pt");
  return montarConversa({ sessao: corridaExemplo, contexto, mensagens: [], decisoes: [] }, {
    ...d.conta.sessoes.conversaDados, factos: d.conta.sessoes.equipa.factos, compostos: d.conta.estilo.compostos, campos: d.biblioteca.nomesValores, lingua: "pt-PT", sep: ",",
  })!;
};
const DO_CARRO = /batter|battery|bateria|kg of fuel|hottest|most worn tyre at|brake almost|combustivel_(sobra|partida)|reta_|pneus_(fim|paragem|lado)|_quente/i;

test("os dados do carro só vão para a IA depois de o piloto aceitar um texto que o diga", async () => {
  let abertos = 0;
  const contar: Extras = async (...a) => { abertos++; return lerFicheiro(...a); };
  // Fechado para todos: nem se pergunta o que aceitou, nem se abre nenhum ficheiro.
  const semTexto = comCarro();
  const r = await montar(contar, null, semTexto);
  assert.equal(semTexto.pedidos.some((p) => p.tabela === "profiles"), false);
  // Como está publicado: quem só aceitou o texto do dia anterior, que não o diz, não manda nada; quem aceitou o que
  // o diz, manda.
  assert.equal(CARRO_NA_IA_DESDE, "2026-12-27");
  const publicado = (versao: string) => montarContexto(comCarro({ data: { termos_versao: versao } }).supabase, "eu", "s1", corridaExemplo, dep);
  assert.ok(chaves(await publicado("2026-12-27")).length > 5);
  const fechados = [r,
    await publicado("2026-12-26"),
    await montar(contar, VERSAO, comCarro({ data: { termos_versao: "2029-12-31" } })),
    await montar(contar, VERSAO, comCarro({ data: { termos_versao: null } })),
    await montar(contar, VERSAO, comCarro({ data: null })),
    await montar(contar, VERSAO, comCarro({ error: { message: "x" } })),
  ];
  for (const x of fechados) {
    assert.deepEqual([chaves(x), x.leituras.linhasCarro, x.leituras.extras], [[], undefined, true]);
    // As notas da voz e o bloco do setup falam da bateria e dos travões em geral: aqui procuram-se os factos.
    assert.doesNotMatch(x.contexto.split("Setup in this game")[0], DO_CARRO);
    const c = voz(x);
    assert.equal(c.valores.some((v) => DO_CARRO.test(v.ref)), false);
    assert.equal(x.contexto, r.contexto);
  }
  assert.equal(abertos, 0);
  const aceitou = comCarro();
  assert.ok(chaves(await montar(contar, VERSAO, aceitou)).length > 10);
  assert.equal(abertos, 7);
  assert.deepEqual(aceitou.pedidos.find((p) => p.tabela === "profiles")!.filtros, { id: "eu" });
});

test("com os dados do carro: os mesmos factos e as mesmas prioridades por escrito e na voz", async () => {
  const pedidas: [string, number][] = [];
  const r = await montar(async (s, v) => { pedidas.push([s, v.numero]); return lerFicheiro(s, v); });
  // Só as voltas limpas do jogo de pneus com mais, uma vez cada.
  assert.deepEqual(pedidas, [8, 9, 10, 11, 12, 13, 14].map((n) => ["s1", n]));
  for (const c of ["reta_gasta", "reta_vazia", "combustivel_partida", "bateria_vazia", "pneus_fim"]) assert.ok((chaves(r) as string[]).includes(c), c);
  assert.match(r.contexto, /\n\nTeam facts[^]*19 kg of fuel at the start[^]*\n\nWorked out by the app[^]*\nSummary: 4 contacts and no penalties\.[^]*\nOnly if they ask: 14 laps, 1 stop [^]*\nPriorities:\n1\. [^]*\n\nSetup in this game /);
  const c = voz(r);
  const nota = c.notas.split("\n");
  assert.ok(nota.some((l) => l.startsWith("Summary: corrida_incidentes.")));
  const ordem = r.plano!.prioridades.map((p) => p.itens[0].ref);
  assert.deepEqual(nota.filter((l) => /^\d\. /.test(l)).map((l) => /: (\w+)/.exec(l)![1]), ordem);
  for (const ref of ordem) assert.ok(c.valores.some((v) => v.ref === ref), ref);
});

test("dos outros carros não sai nada, nem dos ficheiros nem do quadro", async () => {
  const base = comCarro();
  const r = await montar(async (s, v) => {
    const f = ficheiroExemplo(v.numero, v.tempo_ms);
    // Quem lhes tocasse rebentava.
    return Object.defineProperty({ ...f }, "rivais", { enumerable: true, get() { throw new Error("leu os rivais"); } });
  }, VERSAO, base);
  assert.ok((chaves(r) as string[]).includes("reta_gasta"));
  for (const x of [JSON.stringify(r), JSON.stringify(voz(r))]) assert.doesNotMatch(x, /77.?777|rivais|\b333\b/);
  assert.equal(base.pedidos.some((p) => /concorrentes/.test(p.tabela)), false);
});

test("ficheiros em falta, estragados, que rebentam ou que nunca chegam: usam-se os outros, e o debrief abre na mesma", async () => {
  const inteiro = await montar(lerFicheiro);
  // Um não existe, outro está estragado e outro dá erro: sobram quatro voltas.
  const alguns = await montar(async (s, v) => {
    if (v.numero === 8) return null;
    if (v.numero === 9) return lerExtrasDescomprimidos(new Uint8Array([76, 77, 69, 88, 84, 1, 0, 9]));
    if (v.numero === 10) throw new Error("rede");
    return lerFicheiro(s, v);
  });
  assert.equal(alguns.equipa.factos.find((f) => f.chave === "reta_vazia")!.valores.total, 4);
  // Nenhum chega: tudo menos as retas, ao fim do prazo.
  const antes = performance.now();
  const parados = await montar(() => new Promise(() => {}), VERSAO, comCarro(), 40);
  assert.ok(performance.now() - antes < 1_000);
  assert.deepEqual(chaves(parados), chaves(inteiro).filter((c) => !c.startsWith("reta_")));
  assert.deepEqual(chaves(await montar(async () => null)), chaves(parados));
  assert.deepEqual(chaves(await montar(undefined)), chaves(parados));
  assert.equal(parados.leituras.linhasCarro!.length, 14);
});

test("as retas guardam-se uns minutos: os ficheiros não se abrem a cada mensagem, e nunca passam de um piloto para outro", async () => {
  const memoria: MemoriaRetas = new Map();
  let abertos = 0;
  let falha = false;
  const extras: Extras = async (s, v) => { abertos++; return falha && v.numero === 9 ? null : lerFicheiro(s, v); };
  const pedir = async (quem = "eu", sessao = "s1", termos?: Resposta) => {
    abertos = 0;
    const r = await montarContexto(comCarro(termos).supabase, quem, sessao, corridaExemplo, { ...dep, extras, memoria }, { desde: VERSAO });
    return [abertos, chaves(r).filter((c) => c.startsWith("reta_")).length];
  };
  // Se faltou um ficheiro não se guarda: da próxima pode já lá estar.
  falha = true;
  assert.equal((await pedir())[0], 7);
  assert.equal(memoria.size, 0);
  falha = false;
  const [, factos] = await pedir();
  assert.ok(factos > 0);
  assert.deepEqual(await pedir(), [0, factos], "a segunda não abre nenhum");
  // Outro piloto e outra sessão abrem os seus.
  assert.equal((await pedir("outro"))[0], 7);
  assert.equal((await pedir("eu", "s2"))[0], 7);
  // Deixou de ter o texto aceite: o que está guardado não serve.
  assert.deepEqual(await pedir("eu", "s1", { data: { termos_versao: null } }), [0, 0]);
  // Fora de prazo, abrem-se outra vez.
  for (const x of memoria.values()) x.ate = 0;
  assert.equal((await pedir())[0], 7);
  assert.equal(memoria.size, 1, "o que passou do prazo deita-se fora");
  // Nunca cresce sem fim.
  memoria.clear();
  for (let i = 0; i < 300; i++) memoria.set(String(i), { ate: Date.now() + 60_000, factos: [] });
  await pedir();
  assert.ok(memoria.size <= 200, String(memoria.size));
  assert.ok(!memoria.has("0") && memoria.has("299"), "saem os mais antigos");
});
