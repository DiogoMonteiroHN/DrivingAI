// node --experimental-strip-types --test supabase/functions/_shared/licenca.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { acumular, consistencia, falta, nivel, NIVEIS, pontos, REQUISITOS, ritmo, seguranca } from "./licenca.ts";

const limpa = { km: 200, incidentes: 0, contactos: 0, saidas_pista: 0, acidentes_causados: 0, penalizacoes: 0 };

test("segurança: sem dados não se rotula; acidentes causados pesam mais", () => {
  assert.equal(seguranca({ ...limpa, km: 5 }), null);
  assert.equal(seguranca(limpa), 100);
  const saidas = seguranca({ ...limpa, saidas_pista: 4 })!;
  const causou = seguranca({ ...limpa, acidentes_causados: 1 })!;
  assert.ok(saidas > causou, `4 saídas (${saidas}) pesam menos que 1 acidente causado (${causou})`);
  assert.ok(seguranca({ ...limpa, acidentes_causados: 50 })! <= 5);
  assert.equal(seguranca({ ...limpa, contactos: Number.NaN, incidentes: -3 }), 100, "valores estranhos ignorados");
});

test("ritmo e consistência", () => {
  assert.equal(ritmo(90_000, 90_000), 100);
  assert.equal(ritmo(89_000, 90_000), 100, "mais rápido que a referência");
  assert.equal(ritmo(91_800, 90_000), 60, "2 % mais lento");
  assert.equal(ritmo(95_000, 90_000), 0);
  assert.equal(ritmo(0, 90_000), null);
  assert.equal(consistencia([90_000, 90_000]), null, "poucas voltas");
  assert.equal(consistencia([90_000, 90_000, 90_000, 90_000]), 100);
  const irregular = consistencia([90_000, 91_500, 89_200, 92_000, 90_400])!;
  const regular = consistencia([90_000, 90_100, 89_950, 90_050, 90_020])!;
  assert.ok(regular > irregular && regular > 90, `${regular} vs ${irregular}`);
  // Uma volta com um erro grande conta como 107 % da melhor: pesa, mas não destrói tudo.
  const comErro = consistencia([90_000, 90_100, 89_950, 110_000])!;
  assert.ok(comErro < regular, `${comErro} vs ${regular}`);
  assert.equal(ritmo(30_000, 90_000), null, "metade da referência não é uma volta real");
});

test("pontos e escada", () => {
  assert.equal(pontos(["corrida_limpa", "corrida_limpa", "contacto"]), 16);
  assert.equal(pontos(["incidente_causado"]), -15);
  assert.equal(acumular(5, -15), 0, "o total guardado nunca fica abaixo de zero");
  assert.equal(acumular(5, Number.NaN), 5);
  assert.equal(nivel({ pontos: 0, seguranca: null, corridas_limpas: 0 }), "kart");
  assert.equal(nivel({ pontos: 1000, seguranca: null, corridas_limpas: 100 }), "kart", "sem segurança medida não sobe");
  assert.equal(nivel({ pontos: 90, seguranca: 60, corridas_limpas: 6 }), "nacional");
  assert.equal(nivel({ pontos: 90, seguranca: 50, corridas_limpas: 6 }), "iniciacao", "segurança insuficiente trava");
  assert.equal(nivel({ pontos: 10_000, seguranca: 100, corridas_limpas: 999 }), "elite");
  assert.deepEqual(falta({ pontos: 90, seguranca: 60, corridas_limpas: 6 }), {
    proximo: "internacional-c",
    pontos: 70,
    seguranca: 5,
    corridas_limpas: 4,
  });
  assert.equal(falta({ pontos: 10_000, seguranca: 100, corridas_limpas: 999 }), null);
  // Requisitos sempre a subir de nível para nível.
  for (let i = 1; i < NIVEIS.length; i++) {
    const a = REQUISITOS[NIVEIS[i - 1]], b = REQUISITOS[NIVEIS[i]];
    assert.ok(b.pontos > a.pontos && b.seguranca_min > a.seguranca_min && b.corridas_limpas > a.corridas_limpas);
  }
});
