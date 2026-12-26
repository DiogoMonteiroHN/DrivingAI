/** As leituras dos factos da equipa, com a sessão do piloto (RLS: tudo só do dono). Cada uma à
 *  parte: se uma falhar fica `undefined` e a página e o debrief continuam sem ela. */
import type { SupabaseClient } from "@supabase/supabase-js";
import { CARRO_NA_IA_DESDE, carroPodeIr } from "../legal/tipos.ts";
import type { LinhaCarro } from "./carro-factos.ts";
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

/** `desde`: a versão dos textos legais que diz que os números do carro vão para a IA (só os testes a mudam).
 *  O cartão da página segue a mesma regra, porque diz ao piloto que o engenheiro recebe o que ele mostra. */
export async function lerLeiturasEquipa(
  supabase: SupabaseClient, userId: string, sessao: string, desde: string | null = CARRO_NA_IA_DESDE,
): Promise<LeiturasEquipa> {
  const [equipa, resumo, consumo, setups, linhas, podeIr] = await Promise.all([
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
    // Um servidor ainda sem a tabela responde erro, que é "não se sabe".
    ler(supabase.from("lap_extras").select("numero, carro").eq("session_id", sessao).eq("user_id", userId), (d) =>
      ((d ?? []) as LinhaCarro[]).filter((l) => l.carro !== null && typeof l.carro === "object")),
    // Se não se conseguir ler o que o piloto aceitou, é como se não tivesse aceitado.
    desde === null ? false : ler(supabase.from("profiles").select("termos_versao").eq("id", userId).maybeSingle(), (d) =>
      carroPodeIr((d as { termos_versao?: string | null } | null)?.termos_versao, desde)),
  ]);
  const danos = (linhas ?? []).flatMap(({ carro: { ini, fim } }) => [ini?.asa_fe, ini?.asa_fd, fim?.asa_fe, fim?.asa_fd]).filter((x) => typeof x === "number");
  return {
    equipa, resumo, consumo, setups, extras: linhas && linhas.length > 0,
    asaFrente: danos.length > 0 ? { danoPct: Math.max(...danos), ate: Math.max(...linhas!.map((l) => l.numero)) } : null,
    ...(podeIr && linhas ? { linhasCarro: linhas } : {}),
  };
}
