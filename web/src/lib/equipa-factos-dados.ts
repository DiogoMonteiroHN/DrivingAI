/** As leituras dos factos da equipa, com a sessão do piloto (RLS: tudo só do dono). Cada uma à
 *  parte: se uma falhar fica `undefined` e a página e o debrief continuam sem ela. */
import type { SupabaseClient } from "@supabase/supabase-js";
import type { ConsumoFactos, LeiturasEquipa, ResumoSessao, SetupFactos } from "./equipa-factos.ts";
import { lerEquipa } from "./equipa-sessao.ts";

type Resposta = { data: unknown; error: unknown };
/** Uma leitura que falhe (erro da base ou da rede) dá `undefined`, nunca uma exceção. */
async function ler<T>(pedido: PromiseLike<Resposta>, transformar: (data: unknown) => T): Promise<T | undefined> {
  try {
    const { data, error } = await pedido;
    return error ? undefined : transformar(data);
  } catch {
    return undefined;
  }
}
const uma = <T>(x: T | T[] | null | undefined): T | null => (Array.isArray(x) ? x[0] : x) ?? null;

export async function lerLeiturasEquipa(supabase: SupabaseClient, userId: string, sessao: string): Promise<LeiturasEquipa> {
  const [equipa, resumo, consumo, setups, extras] = await Promise.all([
    ler(supabase.from("sessao_equipa").select("resumo").eq("session_id", sessao).maybeSingle(),
      (d) => (d ? lerEquipa((d as { resumo?: unknown }).resumo) : null)),
    ler(supabase.from("session_summaries").select("contactos, penalizacoes, saidas_pista, voltas_apagadas, terminou")
      .eq("session_id", sessao).eq("user_id", userId).maybeSingle(), (d) => d as ResumoSessao | null),
    ler(supabase.from("laps").select("numero, lap_consumo!inner(combustivel_kg, desgaste_pct, composto)")
      .eq("session_id", sessao).eq("user_id", userId), (d) =>
      ((d ?? []) as { numero: number; lap_consumo: Omit<ConsumoFactos, "numero"> | Omit<ConsumoFactos, "numero">[] }[])
        .flatMap((v): ConsumoFactos[] => { const c = uma(v.lap_consumo); return c ? [{ ...c, numero: v.numero }] : []; })),
    ler(supabase.from("laps").select("numero, lap_setups!inner(setup)").eq("session_id", sessao).eq("user_id", userId), (d) =>
      ((d ?? []) as { numero: number; lap_setups: { setup: unknown } | { setup: unknown }[] }[])
        .flatMap((v): SetupFactos[] => { const s = uma(v.lap_setups); return s ? [{ numero: v.numero, setup: s.setup }] : []; })),
    // Se há, e o dano da asa da frente; um servidor ainda sem a tabela responde erro, que é "não se sabe".
    ler(supabase.from("lap_extras").select("numero, a:carro->ini->asa_fe, b:carro->ini->asa_fd, c:carro->fim->asa_fe, d:carro->fim->asa_fd")
      .eq("session_id", sessao).eq("user_id", userId), (d) => {
      const voltas = (d ?? []) as { numero: number; a?: unknown; b?: unknown; c?: unknown; d?: unknown }[];
      const danos = voltas.flatMap((v) => [v.a, v.b, v.c, v.d]).filter((x): x is number => typeof x === "number");
      return { ha: voltas.length > 0, asa: danos.length > 0 ? { danoPct: Math.max(...danos), ate: Math.max(...voltas.map((v) => v.numero)) } : null };
    }),
  ]);
  return { equipa, resumo, consumo, setups, extras: extras?.ha, asaFrente: extras?.asa ?? null };
}
