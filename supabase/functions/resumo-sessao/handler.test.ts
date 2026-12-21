// node --experimental-strip-types --test supabase/functions/resumo-sessao/handler.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { handle } from "./handler.ts";
import type { Guardado } from "../_shared/resumo.ts";

const SID = "00000000-0000-0000-0000-00000000e101";
const resumo = {
  km: 60, incidentes: 0, contactos: 0, saidas_pista: 0, acidentes_causados: 0, penalizacoes: 0,
  voltas_apagadas: 0, adversarios: 19, terminou: true,
};

function deps(
  o: { user?: string | null; estado?: string; tipo?: string; guardar?: string; voltas?: number; programasFeitos?: number } = {},
) {
  const gravados: Guardado[] = [];
  const licencas: unknown[] = [];
  // Programas que a base de dados daria como cumpridos (cada um dá pontos uma só vez).
  const programas: Guardado[] = [];
  const pedidosProgramas: number[] = [];
  const versoes: [number, number][] = [];
  return {
    licencas,
    gravados,
    programas,
    pedidosProgramas,
    versoes,
    d: {
      piloto: async () => (o.user === undefined ? "u1" : o.user),
      sessao: async () => ({
        estado: o.estado ?? "ok",
        tipo: o.tipo ?? "corrida",
        voltas_validas: o.voltas ?? 12,
        voltas_total: o.voltas ?? 12,
      }),
      guardar: async (_u: string, _s: string, tipo: string, r: unknown, eventos: string[], pontos: number[]) => {
        if (o.guardar && o.guardar !== "ok") return o.guardar;
        assert.equal(pontos.length, eventos.length);
        gravados.push({ ...(r as typeof resumo), dia: "2026-12-20", tipo, eventos });
        return "ok";
      },
      programas: async (_u: string, pontos: number) => {
        pedidosProgramas.push(pontos);
        while (programas.length < (o.programasFeitos ?? 0)) {
          programas.push({
            dia: "2026-12-20", tipo: "programa", km: 0, incidentes: 0, contactos: 0, saidas_pista: 0,
            acidentes_causados: 0, penalizacoes: 0, eventos: ["programa_cumprido"],
          });
        }
      },
      resumos: async () => ({ lista: [...gravados, ...programas], ate: gravados.length, programas: programas.length }),
      hoje: () => "2026-12-20",
      gravarLicenca: async (_u: string, ate: number, prog: number, l: unknown) => {
        versoes.push([ate, prog]);
        licencas.push(l);
      },
    },
  };
}

test("guarda o resumo com os eventos e recalcula a licença", async () => {
  const x = deps();
  const r = await handle({ session_id: SID, resumo }, x.d);
  assert.equal(r.status, 201);
  assert.deepEqual(x.gravados[0].eventos, ["corrida_limpa"]);
  assert.equal(r.body.pontos, 10);
  assert.equal(x.licencas.length, 1);
});

test("recusas pela ordem certa, sem gravar nada", async () => {
  for (const [o, body, status] of [
    [{ user: null }, { session_id: SID, resumo }, 401],
    [{}, null, 400],
    [{}, { session_id: "x", resumo }, 400],
    [{}, { session_id: SID, resumo: { ...resumo, km: -1 } }, 400],
    [{ estado: "sessao" }, { session_id: SID, resumo }, 404],
    [{ estado: "antiga" }, { session_id: SID, resumo }, 410],
    [{ guardar: "limite" }, { session_id: SID, resumo }, 429],
    [{ guardar: "antiga" }, { session_id: SID, resumo }, 410],
    [{ guardar: "outra-coisa" }, { session_id: SID, resumo }, 404],
    // km que as voltas gravadas não explicam (lavar a segurança com uma corrida falsa).
    [{ voltas: 2 }, { session_id: SID, resumo: { ...resumo, km: 2_000 } }, 422],
    [{ voltas: 0 }, { session_id: SID, resumo: { ...resumo, km: 0 } }, 422],
  ] as const) {
    const x = deps(o);
    assert.equal((await handle(body, x.d)).status, status, JSON.stringify(o));
    assert.equal(x.licencas.length, 0);
  }
});

test("resumo repetido (resposta perdida): não grava outra vez, mas recalcula a licença", async () => {
  for (const o of [{ estado: "repetido" }, { guardar: "repetido" }]) {
    const x = deps(o);
    const r = await handle({ session_id: SID, resumo }, x.d);
    assert.equal(r.status, 200);
    assert.equal(r.body.repetido, true);
    assert.equal(x.licencas.length, 1);
    assert.equal(x.gravados.length, 0);
  }
});

test("corrida limpa exige voltas gravadas no servidor", async () => {
  const x = deps({ voltas: 2 });
  await handle({ session_id: SID, resumo: { ...resumo, km: 40 } }, x.d);
  assert.deepEqual(x.gravados[0].eventos, []);
});

test("programas de treino: o servidor dá os pontos antes de recalcular, também nos repetidos", async () => {
  const x = deps({ tipo: "treino", programasFeitos: 2 });
  const r = await handle({ session_id: SID, resumo: { ...resumo, km: 0, adversarios: 0 } }, x.d);
  assert.equal(r.status, 201);
  // 12 voltas de treino = treino cumprido (3) + 2 programas (3 cada).
  assert.equal(r.body.pontos, 9);
  assert.deepEqual(x.pedidosProgramas, [3]);
  assert.deepEqual(x.versoes, [[1, 2]]);
  // Repetido: volta a pedir (idempotente do lado da base de dados) e não soma outra vez.
  const y = deps({ estado: "repetido", programasFeitos: 2 });
  const r2 = await handle({ session_id: SID, resumo }, y.d);
  assert.equal(r2.status, 200);
  assert.equal(r2.body.pontos, 6);
  await handle({ session_id: SID, resumo }, y.d);
  assert.equal(y.programas.length, 2);
  assert.deepEqual(y.pedidosProgramas, [3, 3]);
});

test("programas de treino: nada se dá antes de o pedido ser válido", async () => {
  for (const o of [{ user: null }, { estado: "sessao" }, { estado: "antiga" }, { guardar: "limite" }]) {
    const x = deps({ ...o, programasFeitos: 9 });
    await handle({ session_id: SID, resumo }, x.d);
    assert.equal(x.pedidosProgramas.length, 0, JSON.stringify(o));
  }
});
