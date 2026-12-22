// node --experimental-strip-types --test supabase/functions/_shared/regras.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  type Contexto,
  type DadosRegras,
  expandir,
  valoresObservados,
  limparMotivo,
  MAX_ALTERACOES,
  type Momento,
  momento,
  pneusDaClasse,
  regras,
  regrasDaPista,
  setupDaApp,
  validarAlteracoes,
} from "./regras.ts";
import { REGRAS } from "./regras_dados.ts";

const base: Contexto = { categoria: "f1", ano: 2026, jogo: "f1-25", tipo: "treino" };
const f1 = regras().jogo("f1-25")!;
const ok = (c: Contexto, dados: DadosRegras = REGRAS): Momento => {
  const m = momento(c, dados);
  assert.ok(m.ok, JSON.stringify(m));
  return m as Momento;
};
/** Só para os testes da lógica: limites largos em todos os parâmetros (os reais ainda não
 *  foram medidos no jogo, e sem eles tudo é rejeitado). */
const comLimites = (): DadosRegras => {
  const d: DadosRegras = structuredClone(REGRAS);
  for (const p of d.jogos["f1-25"].parametros) Object.assign(p, { min: -1000, max: 1000, passo: 0.01 });
  return d;
};
const D = comLimites();
const f1L = D.jogos["f1-25"];

test("dados: as regras do F1 2026 e do F1 25 existem", () => {
  assert.ok(regras().categoria("f1", 2026));
  assert.ok(f1);
  assert.equal(f1.parametros.length, 23);
  // Nada de chaves herdadas a passar por regras.
  assert.equal(regras().categoria("constructor", 2026), null);
  assert.equal(regras().jogo("__proto__"), null);
});

test("treino e contra-relógio: tudo livre", () => {
  for (const tipo of ["treino", "contra_relogio"] as const) {
    const m = ok({ ...base, tipo });
    assert.equal(m.parc_ferme, false);
    assert.equal(m.livres.length, f1.parametros.length);
    assert.deepEqual(m.bloqueados, []);
  }
});

test("antes da qualificação: aviso de que o setup vai fechar (PLANO §4.3)", () => {
  const m = ok({ ...base, tipo: "treino", proxima: "qualificacao" });
  assert.ok(m.avisos.some((a) => a.codigo === "parc_ferme_a_seguir"));
  const m2 = ok({ ...base, tipo: "treino", proxima: "treino" });
  assert.ok(!m2.avisos.some((a) => a.codigo === "parc_ferme_a_seguir"));
  // Sprint: depois da Sprint o setup é livre até à Q, mas a Q volta a fechar.
  const m3 = ok({ ...base, tipo: "treino", proxima: "qualificacao_sprint" });
  assert.ok(m3.avisos.some((a) => a.codigo === "parc_ferme_a_seguir"));
});

test("parc fermé na qualificação, sprint e corrida: só o que a FIA e o jogo deixam (asa da frente e diferencial)", () => {
  for (const tipo of ["qualificacao", "qualificacao_sprint", "sprint", "corrida"] as const) {
    const m = ok({ ...base, tipo });
    assert.equal(m.parc_ferme, true, tipo);
    assert.deepEqual(m.livres, ["asa_frente", "diferencial_acelerar", "diferencial_sem_acelerar"]);
    // Combustível e pressões são permitidos no regulamento, mas o jogo (pelo que as duas fontes
    // da comunidade dizem em comum) não os deixa: ficam fechados.
    for (const id of ["asa_tras", "altura_frente", "suspensao_tras", "combustivel", "travao_motor", "camber_frente",
      "pressao_pneu_frente_esq", "reparticao_travoes"]) {
      assert.ok(m.bloqueados.includes(id), `${tipo}: ${id}`);
    }
    assert.equal(m.livres.length + m.bloqueados.length, f1.parametros.length);
    assert.equal(m.avisos[0].codigo, "parc_ferme");
    assert.ok(m.avisos.some((a) => a.codigo === "jogo_por_confirmar" && !a.confirmado));
    assert.ok(m.avisos.some((a) => a.codigo === "consequencia"));
    assert.ok(m.fontes.every((f) => f.startsWith("https://")));
  }
});

test("o jogo com o parc fermé desligado não abre o setup (vale o regulamento real)", () => {
  const m = ok({ ...base, tipo: "corrida", parc_ferme_jogo: false });
  assert.equal(m.parc_ferme, true);
  assert.ok(m.bloqueados.includes("asa_tras"));
});

test("só as regras do jogo: livre se o jogo o disser; fechado se não se souber", () => {
  const livre = ok({ ...base, tipo: "corrida", parc_ferme_jogo: false, so_regras_do_jogo: true });
  assert.equal(livre.parc_ferme, false);
  assert.ok(livre.avisos.some((a) => a.codigo === "regras_do_jogo"));
  const naoSei = ok({ ...base, tipo: "corrida", so_regras_do_jogo: true });
  assert.equal(naoSei.parc_ferme, true);
  const ligado = ok({ ...base, tipo: "corrida", parc_ferme_jogo: true, so_regras_do_jogo: true });
  assert.equal(ligado.parc_ferme, true);
  assert.ok(ligado.livres.includes("asa_frente"));
});

test("exceções: Rain Hazard por confirmar não abre nada; ids desconhecidos ignoram-se", () => {
  const m = ok({ ...base, tipo: "corrida", excecoes: ["rain_hazard", "nao_existe", "__proto__"] });
  const sem = ok({ ...base, tipo: "corrida" });
  assert.deepEqual(m.livres, sem.livres);
  assert.ok(m.avisos.some((a) => a.codigo === "excecao_por_confirmar"));
});

test("falha fechada: sem regras para a categoria, o ano ou o jogo", () => {
  assert.deepEqual(momento({ ...base, ano: 2031 }), { ok: false, erro: "sem_regras_categoria" });
  assert.deepEqual(momento({ ...base, categoria: "gt3" }), { ok: false, erro: "sem_regras_categoria" });
  assert.deepEqual(momento({ ...base, categoria: "wec", ano: 2027, jogo: "lmu" }), { ok: false, erro: "sem_regras_categoria" });
  assert.deepEqual(momento({ ...base, jogo: "iracing" }), { ok: false, erro: "sem_regras_jogo" });
  assert.deepEqual(momento({ ...base, tipo: "qualy" as never }), { ok: false, erro: "contexto_invalido" });
  assert.deepEqual(momento(null as never), { ok: false, erro: "contexto_invalido" });
  // Tipos errados (vêm de fora): nunca abrem o setup.
  const corrida = { ...base, tipo: "corrida" as const, parc_ferme_jogo: false };
  for (const mau of [
    { ...corrida, so_regras_do_jogo: "false" },
    { ...corrida, jogo: ["f1-25"] },
    { ...corrida, categoria: ["f1"] },
    { ...corrida, excecoes: 5 },
    { ...corrida, excecoes: [1] },
    { ...corrida, parc_ferme_jogo: "false" },
    { ...corrida, ano: "2026" },
    { ...corrida, proxima: "qualy" },
  ]) {
    assert.deepEqual(momento(mau as never), { ok: false, erro: "contexto_invalido" }, JSON.stringify(mau));
  }
});

test("exceções: só uma confirmada abre parâmetros; vale a mais restritiva nos dois sentidos", () => {
  const d: DadosRegras = structuredClone(REGRAS);
  const pf = d.categorias["f1/2026"].parc_ferme;
  pf.excecoes = [
    { id: "teste_sim", texto: "t", parametros: ["combustivel", "asa_tras"], confirmado: true },
    { id: "teste_nao", texto: "t", parametros: ["altura_frente"], confirmado: false },
  ];
  d.jogos["f1-25"].parc_ferme.editavel.push("asa_tras", "altura_frente", "camber_frente");
  const m = ok({ ...base, tipo: "corrida", excecoes: ["teste_sim", "teste_nao"] }, d);
  assert.ok(m.livres.includes("asa_tras"), "exceção confirmada e o jogo deixa");
  assert.ok(m.bloqueados.includes("combustivel"), "exceção confirmada, mas o jogo não deixa");
  assert.ok(m.bloqueados.includes("altura_frente"), "exceção por confirmar não abre");
  assert.ok(m.bloqueados.includes("camber_frente"), "o jogo deixa, o regulamento não");
});

test("expandir: grupos e ids", () => {
  assert.deepEqual(expandir("diferencial", f1), ["diferencial_acelerar", "diferencial_sem_acelerar"]);
  assert.deepEqual(expandir("asa_frente", f1), ["asa_frente"]);
  assert.deepEqual(expandir("nada", f1), []);
});

// ---------------------------------------------------------------------------------------
const corrida = () => ok({ ...base, tipo: "corrida" }, D);

test("validar: o servidor rejeita mudanças a parâmetros fechados", () => {
  const r = validarAlteracoes(
    [
      { parametro: "asa_frente", de: 20, para: 22, motivo: "Mais apoio à frente para a T6." },
      { parametro: "asa_tras", de: 18, para: 16, motivo: "Mais velocidade na reta." },
      { parametro: "altura_tras", para: 5, motivo: "x" },
    ],
    corrida(),
    f1L,
  );
  assert.deepEqual(r.aceites.map((a) => a.parametro), ["asa_frente"]);
  assert.deepEqual(r.rejeitadas, [
    { parametro: "asa_tras", motivo: "bloqueado" },
    { parametro: "altura_tras", motivo: "bloqueado" },
  ]);
});

test("validar: sem limites medidos no jogo, rejeita (falha fechada)", () => {
  const r = validarAlteracoes([{ parametro: "asa_frente", de: 20, para: 22, motivo: "x" }], ok(base), f1);
  assert.deepEqual(r, { aceites: [], rejeitadas: [{ parametro: "asa_frente", motivo: "sem_limites" }] });
});

test("validar: sem um momento válido do mesmo jogo, nada passa (e nunca lança)", () => {
  const p = [{ parametro: "asa_frente", para: 22, motivo: "x" }];
  for (const m of [momento({ ...base, jogo: "iracing" }), null, undefined, { ok: true } as never]) {
    const r = validarAlteracoes(p, m as never, f1L);
    assert.deepEqual(r.rejeitadas, [{ parametro: "asa_frente", motivo: "momento_invalido" }]);
  }
  const outroJogo = { ...ok(base, D), jogo: "outro" };
  assert.equal(validarAlteracoes(p, outroJogo, f1L).rejeitadas[0].motivo, "momento_invalido");
});

test("validar: um setup atual estragado não deixa passar o `de`", () => {
  const m = ok(base, D);
  for (const mau of [NaN, Infinity, "20", null]) {
    const r = validarAlteracoes([{ parametro: "asa_frente", de: 99, para: 22, motivo: "x" }], m, f1L, { asa_frente: mau });
    assert.deepEqual(r.rejeitadas, [{ parametro: "asa_frente", motivo: "atual_invalido" }], String(mau));
  }
});

test("setup da app: nomes e pressões dos pneus passam aos ids das regras", () => {
  // O que a app grava com a volta (agent/app/src/voltas.rs, setup_json).
  const app = { asa_frente: 30, reparticao_travoes: 56, diferencial_acelerar: 70, nota: "x",
    pneus_psi: { te: 22.5, td: 22.6, fe: 25, fd: 25.1, zz: 1 } };
  assert.deepEqual(setupDaApp(app), {
    asa_frente: 30, reparticao_travoes: 56, diferencial_acelerar: 70, nota: NaN,
    pressao_pneu_tras_esq: 22.5, pressao_pneu_tras_dir: 22.6, pressao_pneu_frente_esq: 25, pressao_pneu_frente_dir: 25.1,
  });
  // Todos os nomes da app existem no jogo.
  for (const [id, v] of Object.entries(setupDaApp(app))) {
    if (!Number.isNaN(v)) assert.ok(f1.parametros.some((p) => p.id === id), id);
  }
  // Com o setup da app como atual, um `de` errado é apanhado.
  const r = validarAlteracoes([{ parametro: "diferencial_acelerar", de: 99, para: 60, motivo: "x" }], ok(base, D), f1L, setupDaApp(app));
  assert.deepEqual(r.rejeitadas, [{ parametro: "diferencial_acelerar", motivo: "de_diferente" }]);
  // Um valor estragado no setup gravado não deixa passar o `de` (fica NaN → atual_invalido).
  const estragado = setupDaApp({ asa_frente: "30", pneus_psi: { fe: "x" } });
  assert.ok(Number.isNaN(estragado.asa_frente) && Number.isNaN(estragado.pressao_pneu_frente_esq));
  const r2 = validarAlteracoes([{ parametro: "asa_frente", de: 99, para: 22, motivo: "x" }], ok(base, D), f1L, estragado);
  assert.deepEqual(r2.rejeitadas, [{ parametro: "asa_frente", motivo: "atual_invalido" }]);
  // Uma lista enorme não é lida toda.
  const muitas = Array.from({ length: 100_000 }, () => ({ parametro: "asa_frente", para: 1, motivo: "x" }));
  const r3 = validarAlteracoes(muitas, ok(base, D), f1L);
  assert.ok(r3.aceites.length + r3.rejeitadas.length <= MAX_ALTERACOES * 4);
  assert.deepEqual(setupDaApp(null), {});
  assert.deepEqual(setupDaApp([1]), {});
});

test("validar: formato, desconhecidos, repetidos e sem mudança", () => {
  const m = ok(base, D);
  const r = validarAlteracoes(
    [
      null,
      "asa",
      { parametro: "asa_frente", para: "22", motivo: "x" },
      { parametro: "asa_frente", para: Infinity, motivo: "x" },
      { parametro: "asa_frente", para: 22, motivo: "   " },
      { parametro: "constructor", para: 1, motivo: "x" },
      { parametro: "__proto__", para: 1, motivo: "x" },
      { parametro: "asa_frente", de: 20, para: 22, motivo: "ok" },
      { parametro: "asa_frente", de: 20, para: 23, motivo: "outra vez" },
      { parametro: "asa_tras", de: 18, para: 18, motivo: "igual" },
    ],
    m,
    f1L,
  );
  assert.deepEqual(r.aceites.map((a) => a.parametro), ["asa_frente"]);
  assert.deepEqual(r.rejeitadas.map((x) => x.motivo), [
    "formato", "formato", "formato", "formato", "formato", "desconhecido", "desconhecido", "repetido", "sem_mudanca",
  ]);
  assert.deepEqual(validarAlteracoes("nada", m, f1L), { aceites: [], rejeitadas: [] });
});

test("validar: `de` tem de bater com o setup atual; sem `de` usa-se o atual", () => {
  const m = ok(base, D);
  const r = validarAlteracoes(
    [
      { parametro: "asa_frente", de: 25, para: 22, motivo: "x" },
      { parametro: "asa_tras", para: 16, motivo: "y" },
      { parametro: "lastro", para: 6, motivo: "igual ao atual" },
    ],
    m,
    f1L,
    { asa_frente: 20, asa_tras: 18, lastro: 6 },
  );
  assert.deepEqual(r.rejeitadas, [
    { parametro: "asa_frente", motivo: "de_diferente" },
    { parametro: "lastro", motivo: "sem_mudanca" },
  ]);
  assert.deepEqual(r.aceites, [{ parametro: "asa_tras", de: 18, para: 16, motivo: "y" }]);
});

test("validar: limites e passo do jogo quando existem", () => {
  const dados: DadosRegras = structuredClone(REGRAS);
  const asa = dados.jogos["f1-25"].parametros.find((p) => p.id === "asa_frente")!;
  Object.assign(asa, { min: 0, max: 50, passo: 1 });
  const jogo = dados.jogos["f1-25"];
  const m = momento(base, dados) as Momento;
  const v = (para: number) => validarAlteracoes([{ parametro: "asa_frente", para, motivo: "x" }], m, jogo);
  assert.equal(v(51).rejeitadas[0].motivo, "fora_dos_limites");
  assert.equal(v(-1).rejeitadas[0].motivo, "fora_dos_limites");
  assert.equal(v(10.5).rejeitadas[0].motivo, "fora_do_passo");
  assert.equal(v(50).aceites.length, 1);
});

test("validar: no máximo MAX_ALTERACOES; motivo limpo e curto", () => {
  const m = ok(base, D);
  const props = f1L.parametros.map((p, i) => ({ parametro: p.id, para: i + 100, motivo: "m" }));
  const r = validarAlteracoes(props, m, f1L);
  assert.equal(r.aceites.length, MAX_ALTERACOES);
  assert.equal(r.rejeitadas.filter((x) => x.motivo === "a_mais").length, f1.parametros.length - MAX_ALTERACOES);
  const longo = validarAlteracoes([{ parametro: "asa_frente", para: 3, motivo: "a\u0000b\u202e c\n\n" + "x".repeat(900) }], m, f1L);
  assert.equal(longo.aceites[0].motivo.length, 300);
  assert.ok(longo.aceites[0].motivo.startsWith("a b c x"));
  assert.equal(limparMotivo("  dois   espaços \t "), "dois espaços");
});

// ---------------------------------------------------------------------------------------
test("pistas: Abu Dhabi pelo id do jogo, com a T16 e as boxes da categoria", () => {
  const p = regrasDaPista("f1", 2026, "f1-25", 14)!;
  assert.equal(p.pista, "yas_marina");
  assert.deepEqual(p.limites_pista?.map((l) => [l.curva, l.consequencia]), [[16, "apaga_volta_e_seguinte"]]);
  // O valor por defeito da categoria não conta como confirmado para a pista.
  assert.deepEqual(p.boxes_kmh, { valor: 80, confirmado: false, da_pista: false });
  const mon = regrasDaPista("f1", 2026, "f1-25", 5)!;
  // Mónaco: as notas da FIA (V3, nota 16) mudam o B1.6.3a para 60 km/h.
  assert.deepEqual(mon.boxes_kmh, { valor: 60, confirmado: true, da_pista: true });
  // Sakhir: não houve GP em Sakhir em 2026 (o GP do Barém foi na Malásia): só regras gerais.
  assert.equal(regrasDaPista("f1", 2026, "f1-25", 3), null);
  assert.equal(regrasDaPista("f1", 2026, "iracing", 14), null);
  assert.equal(regrasDaPista("f1", 2026, "f1-25", 1.5), null);
});

test("pistas: o calendário de 2026 que existe no F1 25", () => {
  const ids = Object.values(REGRAS.pistas)
    .filter((p) => p.categoria === "f1" && p.ano === 2026)
    .map((p) => p.jogos["f1-25"]?.track_id)
    .sort((a, b) => a - b);
  // 22 GP de 2026 no F1 25 (ids da EA). Sem GP em 2026: Sakhir (3), Imola (27), Jeddah (29) e
  // os traçados invertidos (39–41).
  assert.deepEqual(ids, [0, 2, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 19, 20, 26, 30, 31, 32, 42]);
  // Fins de semana Sprint de 2026: China, Miami, Canadá, Grã-Bretanha, Países Baixos e Singapura.
  const sprint = Object.values(REGRAS.pistas)
    .filter((p) => p.fim_de_semana?.formato === "sprint")
    .map((p) => p.jogos["f1-25"].track_id)
    .sort((a, b) => a - b);
  assert.deepEqual(sprint, [2, 6, 7, 12, 26, 30]);
});

test("pistas: limites só em algumas sessões (LTCS) e curva inteira", () => {
  const can = regrasDaPista("f1", 2026, "f1-25", 6)!;
  assert.deepEqual(can.fim_de_semana, { formato: "sprint", confirmado: true });
  assert.deepEqual(can.limites_pista?.map((l) => l.curva), [13, 14]);
  for (const l of can.limites_pista ?? []) {
    assert.deepEqual(l.sessoes, ["treino", "qualificacao_sprint", "qualificacao"]);
    assert.deepEqual(l.onde, []);
  }
  // Sem `sessoes`: vale em todas (ex.: Abu Dhabi).
  assert.equal(regrasDaPista("f1", 2026, "f1-25", 14)!.limites_pista?.[0].sessoes, undefined);
  // Fim de semana normal: sem `fim_de_semana`.
  assert.equal(regrasDaPista("f1", 2026, "f1-25", 13)!.fim_de_semana, undefined);
});

test("pistas: todas com fontes https e ids de jogo únicos", () => {
  const vistos = new Set<string>();
  for (const p of Object.values(REGRAS.pistas)) {
    assert.ok(p.fontes.length > 0 && p.fontes.every((f) => f.url.startsWith("https://")));
    for (const [j, v] of Object.entries(p.jogos)) {
      const k = `${p.categoria}/${p.ano}/${j}/${v.track_id}`;
      assert.ok(!vistos.has(k), k);
      vistos.add(k);
    }
  }
});

test("valores observados: só onde não há limites medidos, e só esses valores passam", () => {
  // O que a base de dados devolve (valores_setup_observados): numeric pode vir em texto.
  const linhas = [
    { valor: "asa_frente", valores: [20, 23] },
    { valor: "pneus_psi.fe", valores: ["25.0", "25.2"] },
    { valor: "camber_frente", valores: [-3.5, -2.7, "0x10", "1e5"] }, // texto estranho: fora
    { valor: "asa_tras", valores: [10] }, // um só valor: fora
    { valor: "lastro", valores: ["x", 2] }, // estragado: fica 1 valor, fora
    { valor: "combustivel", valores: [10, 20] }, // não se usa
    { valor: "pressao_pneu_frente_dir", valores: [1, 2] }, // só por pneus_psi
    { valor: "travao_motor", valores: "50" },
    null, "asa",
  ];
  const j = valoresObservados(f1, linhas);
  const p = (id: string) => j.parametros.find((x) => x.id === id)!;
  assert.deepEqual([p("asa_frente").valores, p("asa_frente").limites], [[20, 23], "observados"]);
  assert.deepEqual(p("pressao_pneu_frente_esq").valores, [25, 25.2]);
  assert.deepEqual(p("camber_frente").valores, [-3.5, -2.7]);
  for (const id of ["asa_tras", "lastro", "combustivel", "pressao_pneu_frente_dir", "travao_motor"]) {
    assert.equal(p(id).valores, undefined, id);
  }
  // Os dados originais não mudam.
  assert.equal(f1.parametros.find((x) => x.id === "asa_frente")!.valores, undefined);
  // Validar: 23 passa; 22 (entre os dois) e 1000 não; sem valores, sem limites.
  const m = ok(base);
  const v = (parametro: string, para: number) => validarAlteracoes([{ parametro, para, motivo: "x" }], m, j);
  assert.equal(v("asa_frente", 23).aceites.length, 1);
  assert.equal(v("asa_frente", 22).rejeitadas[0].motivo, "fora_dos_limites");
  assert.equal(v("asa_frente", 1000).rejeitadas[0].motivo, "fora_dos_limites");
  assert.equal(v("camber_frente", -2.7).aceites.length, 1);
  assert.equal(v("asa_tras", 12).rejeitadas[0].motivo, "sem_limites");
  // Qualquer limite medido (mesmo incompleto) manda sobre o observado.
  const medido = structuredClone(f1);
  Object.assign(medido.parametros.find((x) => x.id === "asa_frente")!, { min: 0, max: 50 });
  const jm = valoresObservados(medido, linhas).parametros.find((x) => x.id === "asa_frente")!;
  assert.deepEqual([jm.min, jm.max, jm.valores, jm.limites], [0, 50, undefined, "medidos"]);
  assert.deepEqual(valoresObservados(f1, "nada").parametros.filter((x) => x.valores), []);
});

// ---------------------------------------------------------------------------------------
// WEC 2026 e Le Mans Ultimate (passo 5.3)

const wec: Contexto = { categoria: "wec", ano: 2026, jogo: "lmu", tipo: "treino" };

test("WEC/LMU: regras existem; o LMU não tem parâmetros (o jogo não publica o setup)", () => {
  const c = regras().categoria("wec", 2026)!;
  assert.ok(c && c.confirmado);
  assert.equal(c.parc_ferme.artigo, "10.2.3");
  const lmu = regras().jogo("lmu")!;
  assert.deepEqual(lmu.parametros, []);
  assert.equal(lmu.parc_ferme.confirmado, false);
  // Diferenças do jogo: as confirmadas têm fonte; há pelo menos uma por confirmar.
  for (const d of lmu.diferencas ?? []) assert.ok(!d.confirmado || d.fonte?.startsWith("https://"), d.texto);
  assert.ok((lmu.diferencas ?? []).some((d) => !d.confirmado));
});

test("WEC/LMU: treino livre (mas nada a sugerir); qualificação em parc fermé com o texto do WEC", () => {
  const t = ok(wec);
  assert.equal(t.parc_ferme, false);
  assert.deepEqual(t.livres, []);
  assert.ok(!t.avisos.some((a) => a.codigo === "parc_ferme_a_seguir"), "sem aviso de fechar até à partida");
  const q = ok({ ...wec, tipo: "qualificacao" });
  assert.equal(q.parc_ferme, true);
  assert.deepEqual(q.livres, []);
  // Aviso próprio (o site não mostra o texto da F1); nenhum "parc_ferme" da F1.
  const pf = q.avisos.find((a) => a.codigo === "parc_ferme_temporario")!;
  assert.match(pf.texto, /Race Control/);
  assert.ok(!q.avisos.some((a) => a.codigo === "parc_ferme"));
  assert.ok(q.avisos.some((a) => a.codigo === "jogo_por_confirmar"));
  assert.ok(q.avisos.some((a) => a.codigo === "outros_permitidos"));
  // O parc fermé do WEC é temporário: a corrida não está fechada pelo regulamento.
  assert.equal(ok({ ...wec, tipo: "corrida" }).parc_ferme, false);
  // Só as regras do jogo: o jogo não deixa nada (editavel vazio) — continua tudo fechado.
  assert.deepEqual(ok({ ...wec, tipo: "qualificacao", so_regras_do_jogo: true }).livres, []);
  // F1 continua com o texto de sempre.
  const f = ok({ ...base, tipo: "corrida" }).avisos.find((a) => a.codigo === "parc_ferme")!;
  assert.match(f.texto, /até à partida/);
});

test("WEC/LMU: nenhuma alteração passa (sem parâmetros no jogo)", () => {
  const lmu = regras().jogo("lmu")!;
  const v = validarAlteracoes([{ parametro: "asa_tras", para: 3, motivo: "x" }], ok(wec), lmu);
  assert.deepEqual(v, { aceites: [], rejeitadas: [{ parametro: "asa_tras", motivo: "desconhecido" }] });
  // O momento do LMU não valida alterações de outro jogo.
  const f = validarAlteracoes([{ parametro: "asa_frente", para: 3, motivo: "x" }], ok(wec), f1);
  assert.equal(f.rejeitadas[0].motivo, "momento_invalido");
});

test("WEC: pneus por classe (Art. 6.5.4 corrigido pelo D10)", () => {
  const h = pneusDaClasse("wec", 2026, "hypercar")!;
  assert.deepEqual(
    [h.alocacao!.treinos_livres, h.alocacao!.hyperpole, h.alocacao!.qualificacao_e_corrida.map((x) => [x.horas, x.pneus])],
    [12, 4, [[6, 18], [8, 26], [10, 32]]],
  );
  const g = pneusDaClasse("wec", 2026, "lmgt3")!;
  assert.deepEqual(
    [g.alocacao!.treinos_livres, g.alocacao!.hyperpole, g.alocacao!.qualificacao_e_corrida.map((x) => [x.horas, x.pneus])],
    [16, 4, [[6, 24], [8, 32], [10, 40]]],
  );
  // LMP2: fora do regulamento do WEC — sem números, só o porquê.
  const p = pneusDaClasse("wec", 2026, "lmp2")!;
  assert.equal(p.alocacao, null);
  assert.ok(p.por_confirmar.length > 0);
  // As regras do campeonato não passam por regras do LMP2; a fonte diz de onde vem o porquê.
  assert.deepEqual(p.regras, []);
  assert.ok(p.fontes.some((f) => f.includes("d10")));
  assert.ok(h.regras.length > 0);
  // Classe ou categoria sem regras de pneus: null (nada inventado).
  assert.equal(pneusDaClasse("wec", 2026, "gt4"), null);
  assert.equal(pneusDaClasse("f1", 2026, "hypercar"), null);
  assert.equal(pneusDaClasse("wec", 2027, "hypercar"), null);
});

test("WEC: pressões e camber de Le Mans (D15); por confirmar sem números", () => {
  const h = pneusDaClasse("wec", 2026, "hypercar")!;
  const lm = h.provas.find((x) => x.prova === "le_mans")!;
  assert.equal(lm.confirmado, true);
  assert.equal(lm.slick_min_bar, 2.1);
  assert.equal(lm.chuva_min_bar_frio, 1.2);
  assert.deepEqual(lm.camber_frente_graus, { min: -2.7, max: -1.0 });
  assert.deepEqual(lm.camber_tras_graus, { min: -2.0, max: -1.0 });
  assert.ok(h.fontes.some((f) => f.includes("d15")));
  for (const classe of ["lmgt3", "lmp2"]) {
    const x = pneusDaClasse("wec", 2026, classe)!.provas.find((p) => p.prova === "le_mans")!;
    assert.equal(x.confirmado, false);
    assert.equal(x.slick_min_bar, undefined);
    assert.equal(x.camber_frente_graus, undefined);
  }
  // Todas as entradas confirmadas com números têm fonte https.
  for (const p of regras().categoria("wec", 2026)!.pressao_camber!.provas) assert.ok(p.documento.startsWith("https://"));
});

test("guarda: um jogo de categoria com mínimos de pressão/camber não tem parâmetros de pressão nem geometria", () => {
  // Os mínimos do WEC (D15) ainda não entram em validarAlteracoes (o de slick é a quente, não
  // serve para o setup a frio). Se se juntarem parâmetros ao LMU, isto obriga a validar primeiro.
  const lmu = regras().jogo("lmu")!;
  assert.ok(regras().categoria("wec", 2026)!.pressao_camber);
  const proibidos = lmu.parametros.filter((p) => p.grupo === "pressao_pneus" || p.grupo === "geometria" || /pressao|camber/.test(p.id));
  assert.deepEqual(proibidos, []);
});
