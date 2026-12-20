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

function deps(o: { user?: string | null; estado?: string; tipo?: string; guardar?: string } = {}) {
  const gravados: Guardado[] = [];
  const licencas: unknown[] = [];
  return {
    licencas,
    gravados,
    d: {
      piloto: async () => (o.user === undefined ? "u1" : o.user),
      sessao: async () => ({ estado: o.estado ?? "ok", tipo: o.tipo ?? "corrida", voltas_validas: 12 }),
      guardar: async (_u: string, _s: string, r: unknown, eventos: string[]) => {
        if (o.guardar && o.guardar !== "ok") return o.guardar;
        gravados.push({ ...(r as typeof resumo), dia: "2026-12-20", tipo: o.tipo ?? "corrida", eventos });
        return "ok";
      },
      resumos: async () => gravados,
      gravarLicenca: async (_u: string, l: unknown) => {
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
    [{ estado: "repetido" }, { session_id: SID, resumo }, 409],
    [{ guardar: "limite" }, { session_id: SID, resumo }, 429],
    [{ guardar: "repetido" }, { session_id: SID, resumo }, 409],
  ] as const) {
    const x = deps(o);
    assert.equal((await handle(body, x.d)).status, status, JSON.stringify(o));
    assert.equal(x.licencas.length, 0);
  }
});
