import "server-only";
import type { SessaoPrograma } from "./programas";
import type { supabaseServidor } from "./supabase";

type Cliente = NonNullable<Awaited<ReturnType<typeof supabaseServidor>>>;

type Consumo = { combustivel_kg: number | null; desgaste_pct: number | null };
type VoltaLida = Omit<SessaoPrograma["laps"][number], "combustivel_kg" | "desgaste_pct"> & {
  lap_consumo?: Consumo | Consumo[] | null;
};

/** As sessões do piloto para avaliar os programas: as últimas 100 que têm voltas (RLS: só
 *  as suas). Só os campos que a avaliação usa, com o consumo de cada volta (lap_consumo, só
 *  do dono; sem linha = volta sem consumo medido). */
export async function sessoesParaProgramas(supabase: Cliente, userId: string): Promise<SessaoPrograma[] | null> {
  const { data, error } = await supabase
    .from("sessions")
    .select("id, created_at, pista, jogo, laps!inner(numero, tempo_ms, valida, microsetores_ms, lap_consumo(combustivel_kg, desgaste_pct))")
    .eq("user_id", userId)
    .order("created_at", { ascending: false })
    .limit(100);
  if (error) return null;
  return ((data ?? []) as (Omit<SessaoPrograma, "laps"> & { laps: VoltaLida[] })[]).map((s) => ({
    ...s,
    laps: s.laps.map(({ lap_consumo, ...v }) => {
      const c = Array.isArray(lap_consumo) ? lap_consumo[0] : lap_consumo;
      return { ...v, combustivel_kg: c?.combustivel_kg ?? null, desgaste_pct: c?.desgaste_pct ?? null };
    }),
  }));
}
