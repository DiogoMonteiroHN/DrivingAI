// node --experimental-strip-types --test supabase/functions/setup-engenheiro/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { type DadosSessao, type Deps, esquema, handle, lerRespostaIa, type RespostaIa, type Resultado } from "./handler.ts";

const S = "11111111-2222-3333-4444-555555555555";

function sessao(over: Partial<DadosSessao> = {}): DadosSessao {
  return {
    jogo: "f1-25",
    ano_regras: 2026,
    pista: "pista:0",
    carro: "f1",
    tipo_sessao: "treino",
    condicoes: { inicio: "seco" },
    voltas: [{ numero: 1, tempo_ms: 90_000, valida: true }],
    curvas: [{ curva: 1, voltas: 1, vmin_kmh: 120 }],
    setup: { asa_frente: 20, asa_tras: 18, pneus_psi: { fe: 23, fd: 23, te: 21, td: 21 } },
    volta_do_setup: 1,
    ...over,
  };
}

/** Valores observados (como a função da base de dados os devolve). */
const OBS = [
  { valor: "asa_frente", valores: ["18", "19", "20", "21", "22"] },
  { valor: "asa_tras", valores: [16, 18, 20] },
  { valor: "pneus_psi.fe", valores: [22.5, 23, 23.5] },
];

function deps(over: Partial<Deps> = {}, ia: RespostaIa = { ok: true, dados: { resumo: "Bom ritmo.", alteracoes: [], avisos: [] }, modelo: "claude-opus-5-5" }) {
  const n = { pedir: 0, gastar: 0, ia: 0, guardar: 0 };
  const visto: { sistema?: string; mensagem?: string; esquema?: Record<string, unknown>; guardado?: Resultado } = {};
  const d: Deps = {
    piloto: async () => "u1",
    pedir: async () => {
      n.pedir++;
      return "ok";
    },
    iaPronta: async () => true,
    gastar: async () => {
      n.gastar++;
      return "ok";
    },
    dados: async () => sessao(),
    observados: async () => OBS,
    ia: async (sistema, mensagem, esq) => {
      n.ia++;
      Object.assign(visto, { sistema, mensagem, esquema: esq });
      return ia;
    },
    guardar: async (_u, _s, r) => {
      n.guardar++;
      visto.guardado = r;
      return true;
    },
    nomeLingua: async (c) => (c === "it-IT" ? "Italiano" : null),
    ...over,
  };
  return { d, n, visto };
}

test("sem sessão: 401; pedido estragado: 400", async () => {
  assert.equal((await handle({ session_id: S, para: "treino" }, deps({ piloto: async () => null }).d)).status, 401);
  const P = { session_id: S, para: "corrida" };
  for (const b of [null, [], "x", { session_id: "x", para: "corrida" }, { session_id: S }, { session_id: S, para: "final" },
    { ...P, lingua: "fr-FR" }, { ...P, so_regras_do_jogo: 1 }, { ...P, excecoes: ["Mudança!"] }, { ...P, excecoes: "chuva" }]) {
    assert.equal((await handle(b, deps().d)).status, 400, JSON.stringify(b));
  }
});

test("plano, limites e sessão de outro piloto", async () => {
  assert.equal((await handle({ session_id: S, para: "treino" }, deps({ pedir: async () => "plano" }).d)).status, 402);
  assert.equal((await handle({ session_id: S, para: "treino" }, deps({ pedir: async () => "limite" }).d)).status, 429);
  const g = deps({ gastar: async () => "limite" });
  assert.equal((await handle({ session_id: S, para: "treino" }, g.d)).status, 429);
  assert.equal(g.n.ia, 0);
  const o = deps({ dados: async () => null });
  assert.equal((await handle({ session_id: S, para: "treino" }, o.d)).status, 404);
  assert.equal(o.n.ia, 0);
});

test("F2 e outras categorias do F1 25: 422, nunca as regras da F1", async () => {
  for (const carro of ["f2", "formula-1", "formula-8", "carro:?", ""]) {
    const x = deps({ dados: async () => sessao({ carro }) });
    assert.equal((await handle({ session_id: S, para: "treino" }, x.d)).status, 422, carro);
    assert.equal(x.n.ia, 0);
    assert.equal(x.n.gastar, 0);
  }
  assert.equal((await handle({ session_id: S, para: "treino" }, deps().d)).status, 201);
});

test("sem regras para o jogo ou o ano: 422, sem IA", async () => {
  for (const s of [sessao({ jogo: "iracing" }), sessao({ ano_regras: 2030 }), sessao({ tipo_sessao: "final" })]) {
    const x = deps({ dados: async () => s });
    assert.equal((await handle({ session_id: S, para: "treino" }, x.d)).status, 422, JSON.stringify(s));
    assert.equal(x.n.ia, 0);
  }
});

test("sem valores conhecidos no jogo: nada a sugerir, sem gastar nem chamar a IA", async () => {
  const x = deps({ observados: async () => [] });
  const r = await handle({ session_id: S, para: "treino" }, x.d);
  assert.equal(r.status, 200);
  assert.deepEqual(r.body.resultado?.sugeriveis, []);
  assert.deepEqual([x.n.gastar, x.n.ia, x.n.guardar], [0, 0, 0]);
});

test("só passam as alterações dentro das regras e dos valores observados", async () => {
  const ia: RespostaIa = {
    ok: true,
    modelo: "claude-opus-5-5",
    dados: {
      resumo: "Subviragem nas curvas lentas.\u0007",
      alteracoes: [
        { parametro: "asa_frente", para: 22, motivo: "Mais apoio à frente nas curvas lentas." },
        { parametro: "asa_tras", para: 17, motivo: "Valor que ninguém usou." },
        { parametro: "pressao_pneu_frente_esq", para: 22.5, motivo: "Menos pressão." },
        { parametro: "camber_frente", para: -3, motivo: "Sem valores conhecidos." },
        { parametro: "inventado", para: 1, motivo: "?" },
      ],
      avisos: ["Poucas voltas.", 7, ""],
    },
  };
  const x = deps({}, ia);
  const r = await handle({ session_id: S, para: "treino", lingua: "en-GB" }, x.d);
  assert.equal(r.status, 201);
  const res = r.body.resultado!;
  assert.deepEqual(res.aceites.map((a) => [a.parametro, a.de, a.para]), [
    ["asa_frente", 20, 22],
    ["pressao_pneu_frente_esq", 23, 22.5],
  ]);
  assert.deepEqual(res.rejeitadas.map((a) => [a.parametro, a.motivo]), [
    ["asa_tras", "fora_dos_limites"],
    ["camber_frente", "sem_limites"],
    ["inventado", "desconhecido"],
  ]);
  assert.equal(res.resumo, "Subviragem nas curvas lentas.");
  assert.deepEqual(res.avisos, ["Poucas voltas."]);
  assert.deepEqual(res.sugeriveis, ["asa_frente", "asa_tras", "pressao_pneu_frente_esq"]);
  assert.equal(res.parc_ferme, false);
  assert.deepEqual(x.visto.guardado, res);
  assert.deepEqual(res.contexto, { para: "treino", lingua: "en-GB", so_regras_do_jogo: false, excecoes: [] });
  // A IA só vê os sugeríveis (no esquema e na mensagem) e a língua pedida.
  const props = (x.visto.esquema as any).properties.alteracoes.items.properties;
  assert.deepEqual(props.parametro.enum, ["asa_frente", "asa_tras", "pressao_pneu_frente_esq"]);
  assert.match(x.visto.sistema!, /inglês britânico/);
  const dados = JSON.parse(x.visto.mensagem!.split("\n")[1]);
  assert.deepEqual(dados.parametros.map((p: any) => [p.id, p.atual]), [["asa_frente", 20], ["asa_tras", 18], ["pressao_pneu_frente_esq", 23]]);
  assert.deepEqual(dados.parametros[0].valores, [18, 19, 20, 21, 22]);
  // O resto do setup vai só como "fixos" (para contexto) e as instruções proíbem recomendá-lo.
  assert.deepEqual(dados.fixos, { pressao_pneu_tras_esq: 21, pressao_pneu_tras_dir: 21, pressao_pneu_frente_dir: 23 });
  assert.equal(dados.setup_atual, undefined);
  assert.match(x.visto.sistema!, /nunca recomendes mudar nenhum parâmetro fora de "alteracoes"/);
});

test("em parc fermé só os parâmetros livres vão à IA; o resto é rejeitado se vier", async () => {
  const ia: RespostaIa = {
    ok: true,
    modelo: "claude-opus-5-5",
    dados: {
      resumo: "x",
      alteracoes: [
        { parametro: "asa_tras", para: 20, motivo: "Fechada em parc fermé." },
        { parametro: "asa_frente", para: 21, motivo: "Permitida." },
      ],
      avisos: [],
    },
  };
  const x = deps({ dados: async () => sessao({ tipo_sessao: "qualificacao" }) }, ia);
  const r = await handle({ session_id: S, para: "treino" }, x.d);
  assert.equal(r.status, 201);
  const res = r.body.resultado!;
  assert.equal(res.parc_ferme, true);
  assert.deepEqual(res.sugeriveis, ["asa_frente"]);
  assert.deepEqual(res.aceites.map((a) => a.parametro), ["asa_frente"]);
  assert.deepEqual(res.rejeitadas, [{ parametro: "asa_tras", motivo: "bloqueado" }]);
  assert.ok(res.avisos_regras.some((a) => a.codigo === "parc_ferme"));
});

test("IA por configurar: 503; IA falhou ou respondeu mal: 502; nada se guarda", async () => {
  const casos: [RespostaIa, number][] = [
    [{ ok: false, erro: "configurar" }, 503],
    [{ ok: false, erro: "falhou" }, 502],
    [{ ok: true, dados: null, modelo: "m" }, 502],
    [{ ok: true, dados: { resumo: "x", alteracoes: "asa" }, modelo: "m" }, 502],
  ];
  for (const [ia, st] of casos) {
    const x = deps({}, ia);
    assert.equal((await handle({ session_id: S, para: "treino" }, x.d)).status, st);
    assert.equal(x.n.guardar, 0);
  }
});

test("lerRespostaIa: textos limpos e listas com teto", () => {
  const r = lerRespostaIa({
    resumo: "a".repeat(2000),
    alteracoes: Array.from({ length: 500 }, () => ({})),
    avisos: Array.from({ length: 20 }, (_, i) => `aviso ${i}\u202e`),
  })!;
  assert.equal(r.resumo.length, 600);
  assert.equal(r.alteracoes.length, 48);
  assert.equal(r.avisos.length, 5);
  assert.equal(r.avisos[0], "aviso 0");
  assert.equal(lerRespostaIa([]), null);
});

test("esquema: o parâmetro só pode ser um dos sugeríveis", () => {
  const e = esquema(["asa_frente"]) as any;
  assert.deepEqual(e.properties.alteracoes.items.properties.parametro.enum, ["asa_frente"]);
  assert.equal(e.additionalProperties, false);
});

test("setup para a corrida depois de um treino: o parc fermé fecha (revisão do 3.2)", async () => {
  const ia: RespostaIa = {
    ok: true,
    modelo: "claude-opus-5-5",
    dados: { resumo: "x", alteracoes: [{ parametro: "asa_tras", para: 20, motivo: "Proibida." }], avisos: [] },
  };
  for (const para of ["corrida", "sprint"]) {
    const x = deps({}, ia);
    const r = await handle({ session_id: S, para }, x.d);
    assert.equal(r.status, 201, para);
    const res = r.body.resultado!;
    assert.equal(res.parc_ferme, true, para);
    assert.deepEqual(res.sugeriveis, ["asa_frente"]);
    assert.deepEqual(res.aceites, []);
    assert.deepEqual(res.rejeitadas, [{ parametro: "asa_tras", motivo: "bloqueado" }]);
  }
  // Qualificação já começada (ex.: a Q2 depois da Q1): fechado (2.ª revisão do 3.2).
  const qi = await handle({ session_id: S, para: "qualificacao_iniciada" }, deps({}, ia).d);
  assert.equal(qi.body.resultado!.parc_ferme, true);
  assert.deepEqual(qi.body.resultado!.rejeitadas, [{ parametro: "asa_tras", motivo: "bloqueado" }]);
  assert.equal(qi.body.resultado!.contexto.para, "qualificacao_iniciada");
  // Para a qualificação, depois de um treino: ainda se pode mudar tudo (com o aviso).
  const q = deps({}, ia);
  const r = await handle({ session_id: S, para: "qualificacao" }, q.d);
  assert.equal(r.body.resultado!.parc_ferme, false);
  assert.ok(r.body.resultado!.avisos_regras.some((a) => a.codigo === "parc_ferme_a_seguir"));
});

test("no máximo 4 alterações; as outras vão para as rejeitadas", async () => {
  const alteracoes = [
    { parametro: "asa_frente", para: 22, motivo: "a" },
    { parametro: "asa_tras", para: 20, motivo: "b" },
    { parametro: "pressao_pneu_frente_esq", para: 22.5, motivo: "c" },
    { parametro: "pressao_pneu_frente_dir", para: 22.5, motivo: "d" },
    { parametro: "pressao_pneu_tras_esq", para: 21.5, motivo: "e" },
  ];
  const obs = [...OBS, { valor: "pneus_psi.fd", valores: [22.5, 23] }, { valor: "pneus_psi.te", valores: [21, 21.5] }];
  const x = deps({ observados: async () => obs }, { ok: true, modelo: "m", dados: { resumo: "x", alteracoes, avisos: [] } });
  const res = (await handle({ session_id: S, para: "treino" }, x.d)).body.resultado!;
  assert.equal(res.aceites.length, 4);
  assert.deepEqual(res.rejeitadas, [{ parametro: "pressao_pneu_tras_esq", motivo: "a_mais" }]);
});

test("IA por configurar: não gasta o limite do dia", async () => {
  const x = deps({ iaPronta: async () => false });
  assert.equal((await handle({ session_id: S, para: "treino" }, x.d)).status, 503);
  assert.deepEqual([x.n.gastar, x.n.ia], [0, 0]);
});

test("6.7: uma língua nova do registo (beta ou ativa) serve, com o nome que lá tem; outra não", async () => {
  const x = deps();
  const r = await handle({ session_id: S, para: "treino", lingua: "it-IT" }, x.d);
  assert.equal(r.status, 201);
  assert.match(x.visto.sistema!, /em Italiano \(código it-IT\)\./);
  const y = deps();
  assert.equal((await handle({ session_id: S, para: "treino", lingua: "de-DE" }, y.d)).status, 400);
  assert.equal(y.n.pedir, 0);
  // As 4 de sempre não perguntam à base de dados.
  let perguntas = 0;
  const z = deps({ nomeLingua: async () => { perguntas++; return null; } });
  assert.equal((await handle({ session_id: S, para: "treino", lingua: "pt-BR" }, z.d)).status, 201);
  assert.equal(perguntas, 0);
});

test("6.7: sem língua no pedido vale pt-PT, sem perguntar à base de dados", async () => {
  let perguntas = 0;
  const x = deps({ nomeLingua: async () => { perguntas++; return null; } });
  assert.equal((await handle({ session_id: S, para: "treino" }, x.d)).status, 201);
  assert.equal(perguntas, 0);
  assert.match(x.visto.sistema!, /português de Portugal/);
});

test("6.7: registo sem resposta ao perguntar uma língua nova: erro, nada vai à IA", async () => {
  const x = deps({ nomeLingua: async () => { throw new Error("bd"); } });
  await assert.rejects(handle({ session_id: S, para: "treino", lingua: "it-IT" }, x.d));
  assert.equal(x.n.ia, 0);
});

test("5.3: LMU (WEC) dá as regras do momento sem chamar a IA; noutro ano continua a falhar fechado", async () => {
  const lmu = sessao({ jogo: "lmu", carro: "carro:x", setup: null, volta_do_setup: null });
  const x = deps({ dados: async () => lmu });
  const r = await handle({ session_id: S, para: "treino" }, x.d);
  assert.equal(r.status, 200);
  assert.deepEqual(r.body.resultado?.sugeriveis, []);
  assert.deepEqual(r.body.resultado?.livres, []);
  assert.deepEqual([x.n.gastar, x.n.ia, x.n.guardar], [0, 0, 0]);
  const q = deps({ dados: async () => ({ ...lmu, tipo_sessao: "qualificacao" }) });
  const rq = await handle({ session_id: S, para: "corrida" }, q.d);
  assert.equal(rq.status, 200);
  assert.equal(rq.body.resultado?.parc_ferme, true);
  assert.ok(rq.body.resultado?.avisos_regras.some((a) => a.codigo === "jogo_por_confirmar"));
  assert.equal(q.n.ia, 0);
  const y = deps({ dados: async () => ({ ...lmu, ano_regras: 2027 }) });
  assert.equal((await handle({ session_id: S, para: "treino" }, y.d)).status, 422);
  assert.equal(y.n.ia, 0);
});
