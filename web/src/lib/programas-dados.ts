import "server-only";
import type { SessaoPrograma } from "./programas";
import type { supabaseServidor } from "./supabase";

type Cliente = NonNullable<Awaited<ReturnType<typeof supabaseServidor>>>;

/** As sessões do piloto para avaliar os programas: as últimas 100 que têm voltas (RLS: só
 *  as suas). Só os campos que a avaliação usa. */
export async function sessoesParaProgramas(supabase: Cliente, userId: string): Promise<SessaoPrograma[] | null> {
  const { data, error } = await supabase
    .from("sessions")
    .select("id, created_at, pista, jogo, laps!inner(numero, tempo_ms, valida, microsetores_ms)")
    .eq("user_id", userId)
    .order("created_at", { ascending: false })
    .limit(100);
  return error ? null : ((data ?? []) as SessaoPrograma[]);
}
