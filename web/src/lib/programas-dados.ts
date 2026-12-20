import "server-only";
import type { SessaoPrograma } from "./programas";
import type { supabaseServidor } from "./supabase";

type Cliente = NonNullable<Awaited<ReturnType<typeof supabaseServidor>>>;

/** As sessões do piloto para avaliar os programas (as últimas 100; RLS: só as suas). */
export async function sessoesParaProgramas(supabase: Cliente, userId: string): Promise<SessaoPrograma[] | null> {
  const { data, error } = await supabase
    .from("sessions")
    .select("id, created_at, pista, jogo, laps(numero, tempo_ms, valida, microsetores_ms)")
    .eq("user_id", userId)
    .order("created_at", { ascending: false })
    .limit(100);
  return error ? null : ((data ?? []) as SessaoPrograma[]);
}
