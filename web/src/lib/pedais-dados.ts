import "server-only";
import type { SupabaseClient } from "@supabase/supabase-js";
import { trocosDasMedidas, trocosDetetados } from "./duelo";
import { lerFicheiro } from "./duelo-dados";
import { analisarPedais, type AnalisePedais } from "./pedais";

/** Quantas voltas se leem (cada uma é um download): as mais rápidas da sessão. */
export const MAX_VOLTAS_PEDAIS = 5;

type Volta = { id: string; valida: boolean; tempo_ms: number | null; ficheiro_storage?: string | null };

/** Pedais e volante nas voltas válidas mais rápidas desta sessão (com o ficheiro da
 *  telemetria). As curvas são as da melhor (a numeração da sessão). `null` sem voltas com
 *  ficheiro legível. */
export async function carregarPedais(supabase: SupabaseClient, voltas: Volta[]): Promise<AnalisePedais | null> {
  const boas = voltas
    .filter((v) => v.valida && v.tempo_ms && v.tempo_ms > 0 && v.ficheiro_storage)
    .sort((a, b) => (a.tempo_ms as number) - (b.tempo_ms as number))
    .slice(0, MAX_VOLTAS_PEDAIS);
  if (boas.length === 0) return null;
  const [lidas, medidas] = await Promise.all([
    Promise.all(boas.map((v) => lerFicheiro(supabase, v.ficheiro_storage ?? null))),
    supabase.from("corner_metrics").select("curva, travagem_m, aceleracao_m").eq("lap_id", boas[0].id),
  ]);
  const ok = lidas.filter((v): v is NonNullable<typeof v> => !!v && v.amostras.length > 1);
  if (ok.length === 0) return null;
  const comprimento = Math.min(...ok.map((v) => v.comprimentoM));
  const doMapa = medidas.error ? [] : trocosDasMedidas((medidas.data ?? []) as never[], comprimento);
  const curvas = doMapa.length ? doMapa : trocosDetetados(ok[0].amostras, comprimento);
  return analisarPedais(ok.map((v) => v.amostras), curvas);
}
