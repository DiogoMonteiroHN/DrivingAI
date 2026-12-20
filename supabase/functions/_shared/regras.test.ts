// node --experimental-strip-types --test supabase/functions/_shared/regras.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  type Contexto,
  type DadosRegras,
  expandir,
  limparMotivo,
  MAX_ALTERACOES,
  type Momento,
  momento,
  regras,
  regrasDaPista,
  validarAlteracoes,
} from "./regras.ts";
import { REGRAS } from "./regras_dados.ts";

const base: Contexto = { categoria: "f1", ano: 2026, jogo: "f1-25", tipo: "treino" };
const f1 = regras().jogo("f1-25")!;
const ok = (c: Contexto): Momento => {
  const m = momento(c);
  assert.ok(m.ok, JSON.stringify(m));
  return m as Momento;
};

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

test("parc fermé na qualificação, sprint e corrida: só asa da frente, pressões, travagem e diferencial", () => {
  for (const tipo of ["qualificacao", "qualificacao_sprint", "sprint", "corrida"] as const) {
    const m = ok({ ...base, tipo });
    assert.equal(m.parc_ferme, true, tipo);
    assert.deepEqual(m.livres, [
      "asa_frente",
      "diferencial_acelerador",
      "diferencial_sem_acelerador",
      "reparticao_travagem",
      "pressao_pneu_frente_esq",
      "pressao_pneu_frente_dir",
      "pressao_pneu_tras_esq",
      "pressao_pneu_tras_dir",
    ]);
    // Combustível é permitido no regulamento, mas o jogo (por confirmar) não o lista: fica fechado.
    for (const id of ["asa_tras", "altura_frente", "suspensao_tras", "combustivel", "travao_motor", "camber_frente"]) {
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
  assert.deepEqual(momento({ ...base, categoria: "wec" }), { ok: false, erro: "sem_regras_categoria" });
  assert.deepEqual(momento({ ...base, jogo: "iracing" }), { ok: false, erro: "sem_regras_jogo" });
  assert.deepEqual(momento({ ...base, tipo: "qualy" as never }), { ok: false, erro: "contexto_invalido" });
  assert.deepEqual(momento(null as never), { ok: false, erro: "contexto_invalido" });
});

test("expandir: grupos e ids", () => {
  assert.deepEqual(expandir("diferencial", f1), ["diferencial_acelerador", "diferencial_sem_acelerador"]);
  assert.deepEqual(expandir("asa_frente", f1), ["asa_frente"]);
  assert.deepEqual(expandir("nada", f1), []);
});

// ---------------------------------------------------------------------------------------
const corrida = () => ok({ ...base, tipo: "corrida" });

test("validar: o servidor rejeita mudanças a parâmetros fechados", () => {
  const r = validarAlteracoes(
    [
      { parametro: "asa_frente", de: 20, para: 22, motivo: "Mais apoio à frente para a T6." },
      { parametro: "asa_tras", de: 18, para: 16, motivo: "Mais velocidade na reta." },
      { parametro: "altura_tras", para: 5, motivo: "x" },
    ],
    corrida(),
    f1,
  );
  assert.deepEqual(r.aceites.map((a) => a.parametro), ["asa_frente"]);
  assert.deepEqual(r.rejeitadas, [
    { parametro: "asa_tras", motivo: "bloqueado" },
    { parametro: "altura_tras", motivo: "bloqueado" },
  ]);
  assert.deepEqual(r.sem_limites, ["asa_frente"]);
});

test("validar: formato, desconhecidos, repetidos e sem mudança", () => {
  const m = ok(base);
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
    f1,
  );
  assert.deepEqual(r.aceites.map((a) => a.parametro), ["asa_frente"]);
  assert.deepEqual(r.rejeitadas.map((x) => x.motivo), [
    "formato", "formato", "formato", "formato", "formato", "desconhecido", "desconhecido", "repetido", "sem_mudanca",
  ]);
  assert.deepEqual(validarAlteracoes("nada", m, f1), { aceites: [], rejeitadas: [], sem_limites: [] });
});

test("validar: `de` tem de bater com o setup atual; sem `de` usa-se o atual", () => {
  const m = ok(base);
  const r = validarAlteracoes(
    [
      { parametro: "asa_frente", de: 25, para: 22, motivo: "x" },
      { parametro: "asa_tras", para: 16, motivo: "y" },
      { parametro: "lastro", para: 6, motivo: "igual ao atual" },
    ],
    m,
    f1,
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
  assert.deepEqual(v(50).sem_limites, []);
});

test("validar: no máximo MAX_ALTERACOES; motivo limpo e curto", () => {
  const m = ok(base);
  const props = f1.parametros.map((p, i) => ({ parametro: p.id, para: i + 100, motivo: "m" }));
  const r = validarAlteracoes(props, m, f1);
  assert.equal(r.aceites.length, MAX_ALTERACOES);
  assert.equal(r.rejeitadas.filter((x) => x.motivo === "a_mais").length, f1.parametros.length - MAX_ALTERACOES);
  const longo = validarAlteracoes([{ parametro: "asa_frente", para: 3, motivo: "a\u0000b\u202e c\n\n" + "x".repeat(900) }], m, f1);
  assert.equal(longo.aceites[0].motivo.length, 300);
  assert.ok(longo.aceites[0].motivo.startsWith("a b c x"));
  assert.equal(limparMotivo("  dois   espaços \t "), "dois espaços");
});

// ---------------------------------------------------------------------------------------
test("pistas: Abu Dhabi pelo id do jogo, com a T16 e as boxes da categoria", () => {
  const p = regrasDaPista("f1", 2026, "f1-25", 14)!;
  assert.equal(p.pista, "yas_marina");
  assert.deepEqual(p.limites_pista?.map((l) => [l.curva, l.consequencia]), [[16, "apaga_volta_e_seguinte"]]);
  assert.deepEqual(p.boxes_kmh, { valor: 80, confirmado: true, da_pista: false });
  const mon = regrasDaPista("f1", 2026, "f1-25", 5)!;
  assert.deepEqual(mon.boxes_kmh, { valor: 60, confirmado: true, da_pista: true });
  assert.equal(regrasDaPista("f1", 2026, "f1-25", 10), null);
  assert.equal(regrasDaPista("f1", 2026, "iracing", 14), null);
  assert.equal(regrasDaPista("f1", 2026, "f1-25", 1.5), null);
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
