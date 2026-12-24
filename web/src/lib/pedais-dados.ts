import "server-only";
import type { SupabaseClient } from "@supabase/supabase-js";
import { trocosDasMedidas, trocosDetetados } from "./duelo";
import { lerFicheiro } from "./duelo-dados";
import { analisarPedais, type AnalisePedais } from "./pedais";

/** Quantas voltas se leem (cada uma é um download): as mais rápidas da sessão. */
export const MAX_VOLTAS_PEDAIS = 5;
/** Só voltas de ritmo: até 105 % da melhor (fora as de saída, arrefecimento e tráfego). */
const RITMO = 1.05;

type Volta = { id: string; valida: boolean; tempo_ms: number | null; ficheiro_storage?: string | null };

export type ResultadoPedais =
  | { tipo: "ok"; analise: AnalisePedais }
  | { tipo: "semVoltas" }
  | { tipo: "falhou" };

/** Pedais e volante nas voltas válidas mais rápidas desta sessão (com o ficheiro da
 *  telemetria, sem boxes nem flashbacks). As curvas são as da melhor (a numeração da sessão).
 *  Sem medidas por curva contam-se 1, 2, 3… na própria volta, menos com os números oficiais
 *  (`oficiais`): aí ficam sem número, para não chamar 2 à curva 4. */
export async function carregarPedais(
  supabase: SupabaseClient, voltas: Volta[], chuva: boolean, oficiais: boolean,
): Promise<ResultadoPedais> {
  const validas = voltas.filter((v) => v.valida && v.tempo_ms && v.tempo_ms > 0);
  if (validas.length === 0) return { tipo: "semVoltas" };
  const melhor = Math.min(...validas.map((v) => v.tempo_ms as number));
  const boas = validas
    .filter((v) => v.ficheiro_storage && (v.tempo_ms as number) <= melhor * RITMO)
    .sort((a, b) => (a.tempo_ms as number) - (b.tempo_ms as number))
    .slice(0, MAX_VOLTAS_PEDAIS);
  if (boas.length === 0) return { tipo: "semVoltas" };
  const [lidas, medidas] = await Promise.all([
    Promise.all(boas.map((v) => lerFicheiro(supabase, v.ficheiro_storage ?? null).catch(() => null))),
    supabase.from("corner_metrics").select("curva, travagem_m, aceleracao_m").eq("lap_id", boas[0].id),
  ]);
  const ok = lidas.filter((v): v is NonNullable<typeof v> => !!v && v.amostras.length > 1 && !v.boxes && v.flashbacks === 0);
  if (ok.length === 0) {
    // Havia voltas mas nenhuma se leu (ou eram todas de boxes/flashback): diz-se, não se esconde.
    if (lidas.every((v) => v === null)) console.error("pedais: não foi possível ler nenhuma volta da sessão");
    return lidas.every((v) => v === null) ? { tipo: "falhou" } : { tipo: "semVoltas" };
  }
  const comprimento = Math.min(...ok.map((v) => v.comprimentoM));
  if (medidas.error) console.error("pedais: corner_metrics", medidas.error.message);
  const doMapa = medidas.error ? [] : trocosDasMedidas((medidas.data ?? []) as never[], comprimento);
  const curvas = doMapa.length || oficiais ? doMapa : trocosDetetados(ok[0].amostras, comprimento);
  return { tipo: "ok", analise: analisarPedais(ok.map((v) => v.amostras), curvas, chuva) };
}
