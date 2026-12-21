import "server-only";
import { type Estado, lerProgramasDaBase, type SessaoPrograma } from "./programas";
import type { supabaseServidor } from "./supabase";

type Cliente = NonNullable<Awaited<ReturnType<typeof supabaseServidor>>>;

type Consumo = { combustivel_kg: number | null; desgaste_pct: number | null; composto: number | null };
type VoltaLida = Omit<SessaoPrograma["laps"][number], "combustivel_kg" | "desgaste_pct" | "composto"> & {
  lap_consumo?: Consumo | Consumo[] | null;
};

/** As sessões do piloto para avaliar os programas: as últimas 100 que têm voltas (RLS: só
 *  as suas). Só os campos que a avaliação usa, com o consumo de cada volta (lap_consumo, só
 *  do dono; sem linha = volta sem consumo medido). */
export async function sessoesParaProgramas(supabase: Cliente, userId: string): Promise<SessaoPrograma[] | null> {
  const ler = (voltas: string) =>
    supabase
      .from("sessions")
      .select(`id, created_at, pista, jogo, laps!inner(${voltas})`)
      .eq("user_id", userId)
      .order("created_at", { ascending: false })
      .limit(100);
  const base = "numero, tempo_ms, valida, microsetores_ms";
  let { data, error } = await ler(`${base}, lap_consumo(combustivel_kg, desgaste_pct, composto)`);
  // Base de dados ainda sem a tabela do consumo (migração 20261220019000 por aplicar): os
  // outros programas continuam a funcionar, o de pneus fica por fazer.
  if (error) ({ data, error } = await ler(base));
  if (error) return null;
  return ((data ?? []) as unknown as (Omit<SessaoPrograma, "laps"> & { laps: VoltaLida[] })[]).map((s) => ({
    ...s,
    laps: s.laps.map(({ lap_consumo, ...v }) => {
      const c = Array.isArray(lap_consumo) ? lap_consumo[0] : lap_consumo;
      return { ...v, combustivel_kg: c?.combustivel_kg ?? null, desgaste_pct: c?.desgaste_pct ?? null, composto: c?.composto ?? null };
    }),
  }));
}

/** Travagem, setup A/B e chuva: medidos pela base de dados (meus_programas_extra). Se a
 *  função ainda não existir ou falhar, ficam "em preparação" (lista vazia). */
export async function programasDaBase(supabase: Cliente): Promise<Estado[]> {
  const { data, error } = await supabase.rpc("meus_programas_extra");
  return error ? [] : lerProgramasDaBase(data);
}

/** Os pontos que cada programa já deu à licença (license_events, RLS: só os do próprio). Os
 *  pontos só os dá o servidor (atribuir_pontos_programas); aqui só se leem. Sem a coluna
 *  (migração 20261220035000 por aplicar) ou com erro: nenhum (a página não mostra pontos). */
export async function pontosDosProgramas(supabase: Cliente): Promise<Map<string, number>> {
  const { data, error } = await supabase
    .from("license_events")
    .select("programa, pontos")
    .eq("tipo", "programa_cumprido");
  const m = new Map<string, number>();
  if (error || !Array.isArray(data)) return m;
  for (const r of data as { programa: unknown; pontos: unknown }[]) {
    if (typeof r.programa === "string" && typeof r.pontos === "number" && r.pontos > 0) m.set(r.programa, r.pontos);
  }
  return m;
}
