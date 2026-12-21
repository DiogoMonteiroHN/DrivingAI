// node --experimental-strip-types --test supabase/functions/_shared/resumo.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  coerente,
  eventosDoResumo,
  type Guardado,
  licencaDe,
  MAX_POSITIVOS_DIA,
  pontosQueContam,
  positivosDoDia,
  type Resumo,
  validarResumo,
} from "./resumo.ts";

const limpo: Resumo = {
  km: 60,
  incidentes: 0,
  contactos: 0,
  saidas_pista: 0,
  acidentes_causados: 0,
  penalizacoes: 0,
  voltas_apagadas: 0,
  adversarios: 19,
  terminou: true,
};

test("validação: aceita o normal, recusa o impossível (sem corrigir em silêncio)", () => {
  assert.deepEqual(validarResumo(limpo), limpo);
  assert.equal(validarResumo({ ...limpo, km: -1 }), null);
  assert.equal(validarResumo({ ...limpo, km: 5_000 }), null);
  assert.equal(validarResumo({ ...limpo, contactos: 1.5 }), null);
  assert.equal(validarResumo({ ...limpo, contactos: "2" }), null);
  assert.equal(validarResumo({ ...limpo, adversarios: 99 }), null);
  assert.equal(validarResumo({ ...limpo, terminou: "sim" }), null);
  assert.equal(validarResumo({ ...limpo, km: Number.NaN }), null);
  assert.equal(validarResumo([limpo]), null);
  assert.equal(validarResumo(null), null);
  const { contactos: _c, ...sem } = limpo;
  assert.equal(validarResumo(sem), null, "campo em falta");
});

test("eventos: corrida limpa só com distância, adversários e sem toques", () => {
  const corrida = { tipo: "corrida", voltas_validas: 20, voltas_total: 20 };
  assert.deepEqual(eventosDoResumo(limpo, corrida), ["corrida_limpa"]);
  assert.deepEqual(eventosDoResumo({ ...limpo, km: 5 }, corrida), [], "curta demais");
  assert.deepEqual(eventosDoResumo({ ...limpo, adversarios: 0 }, corrida), [], "a solo");
  assert.deepEqual(eventosDoResumo({ ...limpo, terminou: false }, corrida), [], "não terminou");
  assert.deepEqual(eventosDoResumo(limpo, { ...corrida, voltas_validas: 2 }), [], "sem voltas gravadas");
  assert.deepEqual(eventosDoResumo({ ...limpo, contactos: 2 }, corrida), ["contacto", "contacto"]);
  assert.equal(eventosDoResumo({ ...limpo, contactos: 400 }, corrida).length, 10, "teto por sessão");
  // Treino: conta pelas voltas válidas que o servidor tem, não pelo que a app diz.
  assert.deepEqual(eventosDoResumo(limpo, { tipo: "treino", voltas_validas: 5, voltas_total: 5 }), ["treino_cumprido"]);
  assert.deepEqual(eventosDoResumo(limpo, { tipo: "treino", voltas_validas: 4, voltas_total: 9 }), []);
});

const dia = (d: string, tipo: string, eventos: string[], extra: Partial<Guardado> = {}): Guardado => ({
  dia: d, tipo, km: 60, incidentes: 0, contactos: 0, saidas_pista: 0, acidentes_causados: 0, penalizacoes: 0,
  eventos, ...extra,
});

test("licença: limite diário de pontos positivos; negativos contam sempre; nunca abaixo de 0", () => {
  const muitas = Array.from({ length: 10 }, () => dia("2026-12-20", "corrida", ["corrida_limpa"]));
  const l = licencaDe(muitas);
  assert.equal(l.pontos, MAX_POSITIVOS_DIA, "10 corridas limpas no mesmo dia não dão 100 pontos");
  assert.equal(l.corridas_limpas, MAX_POSITIVOS_DIA / 10, "só contam as que deram pontos");
  const comToques = licencaDe([...muitas, dia("2026-12-20", "corrida", ["contacto", "contacto"], { contactos: 2 })]);
  assert.equal(comToques.pontos, MAX_POSITIVOS_DIA - 8);
  assert.equal(licencaDe([dia("2026-12-20", "corrida", ["incidente_causado"])]).pontos, 0, "nunca negativo");
  // Dias diferentes somam.
  const dias = ["2026-12-18", "2026-12-19", "2026-12-20"].map((d) => dia(d, "corrida", ["corrida_limpa"]));
  assert.equal(licencaDe(dias).pontos, 30);
});

test("licença: segurança só com km de corrida; o nível sobe degrau a degrau", () => {
  const treinos = Array.from({ length: 5 }, (_, i) => dia(`2026-12-1${i}`, "treino", ["treino_cumprido"], { km: 100 }));
  assert.equal(licencaDe(treinos).seguranca, null, "km de treino não contam");
  assert.equal(licencaDe(treinos).nivel, "kart");
  const corridas = Array.from({ length: 6 }, (_, i) => dia(`2026-12-1${i}`, "corrida", ["corrida_limpa"]));
  const l = licencaDe(corridas);
  assert.equal(l.seguranca, 100);
  assert.equal(l.pontos, 60);
  assert.equal(l.corridas_limpas, 6);
  assert.equal(l.nivel, "iniciacao");
});

test("coerência: km que as voltas gravadas não explicam são recusados", () => {
  assert.ok(coerente(limpo, { tipo: "corrida", voltas_validas: 10, voltas_total: 10 }));
  assert.ok(!coerente({ ...limpo, km: 2_000 }, { tipo: "corrida", voltas_validas: 10, voltas_total: 10 }));
  assert.ok(!coerente({ ...limpo, km: 0 }, { tipo: "corrida", voltas_validas: 0, voltas_total: 0 }), "corrida sem voltas");
  assert.ok(coerente({ ...limpo, km: 0 }, { tipo: "treino", voltas_validas: 0, voltas_total: 0 }));
});

test("pontos que contam: o histórico bate com o total (limite diário)", () => {
  assert.deepEqual(pontosQueContam(["corrida_limpa", "contacto"], 0), [10, -4]);
  assert.deepEqual(pontosQueContam(["corrida_limpa", "treino_cumprido"], 25), [0, 3]);
  const hoje = [dia("2026-12-20", "corrida", ["corrida_limpa"]), dia("2026-12-20", "corrida", ["corrida_limpa", "lixo"])];
  assert.equal(positivosDoDia(hoje, "2026-12-20"), 20);
  assert.equal(positivosDoDia(hoje, "2026-12-19"), 0);
  // Treino e corrida no mesmo dia partilham o limite; eventos desconhecidos valem 0.
  const misto = [
    dia("2026-12-20", "treino", ["treino_cumprido", "xyz"]),
    dia("2026-12-20", "corrida", ["corrida_limpa"]),
    dia("2026-12-20", "corrida", ["corrida_limpa"]),
    dia("2026-12-20", "corrida", ["corrida_limpa"]),
  ];
  const l = licencaDe(misto);
  assert.equal(l.pontos, 23 + 0, "3 + 10 + 10 = 23; a terceira corrida passava os 30");
  assert.equal(l.corridas_limpas, 2);
});

test("programas de treino: contam fora do limite diário e não tiram lugar a outros pontos", () => {
  const vazio = { km: 0, incidentes: 0, contactos: 0, saidas_pista: 0, acidentes_causados: 0, penalizacoes: 0 };
  const corrida = (dia: string): Guardado => ({ ...vazio, dia, tipo: "corrida", km: 50, eventos: ["corrida_limpa"] });
  const programa = (dia: string): Guardado => ({ ...vazio, dia, tipo: "programa", eventos: ["programa_cumprido"] });
  // 3 corridas limpas enchem o dia (30); os 9 programas no mesmo dia contam todos (27).
  const lista = [corrida("2026-12-20"), corrida("2026-12-20"), corrida("2026-12-20"),
    ...Array.from({ length: 9 }, () => programa("2026-12-20"))];
  const l = licencaDe(lista);
  assert.equal(l.pontos, 57);
  assert.equal(l.corridas_limpas, 3);
  // Os programas não gastam o limite do dia para o resumo seguinte.
  assert.equal(positivosDoDia([programa("2026-12-20"), programa("2026-12-20")], "2026-12-20"), 0);
  // Por ordem: um programa antes de muitos negativos não fica "guardado" abaixo de zero.
  const neg: Guardado = { ...vazio, dia: "2026-12-21", tipo: "corrida", eventos: Array(5).fill("contacto") };
  assert.equal(licencaDe([programa("2026-12-20"), neg]).pontos, 0);
  assert.equal(licencaDe([neg, programa("2026-12-21")]).pontos, 3);
  // Um programa não é km de corrida (não mexe na segurança).
  assert.equal(licencaDe(Array.from({ length: 9 }, () => programa("2026-12-20"))).seguranca, null);
});
