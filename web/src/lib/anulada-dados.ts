/** Lê onde o jogo anulou as voltas de uma sessão (`laps.anulada_m`), por número da volta. */
import type { SupabaseClient } from "@supabase/supabase-js";

/** À parte da consulta da sessão: numa base de dados ainda sem a coluna (ou com erro a ler),
 *  a página mostra-se na mesma, só sem o sítio. */
export async function lerAnuladas(supabase: SupabaseClient, sessao: string): Promise<Map<number, number>> {
  const { data, error } = await supabase
    .from("laps")
    .select("numero, anulada_m")
    .eq("session_id", sessao)
    .eq("valida", false)
    .not("anulada_m", "is", null);
  if (error || !data) return new Map();
  return new Map((data as { numero: number; anulada_m: number }[]).map((v) => [v.numero, v.anulada_m]));
}
