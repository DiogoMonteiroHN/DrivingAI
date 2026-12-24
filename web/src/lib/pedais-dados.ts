import "server-only";
import type { SupabaseClient } from "@supabase/supabase-js";
import { trocosDaSessao, trocosDetetados, type MedidaTroco } from "./duelo";
import { lerFicheiro } from "./duelo-dados";
import { analisarPedais, type AnalisePedais } from "./pedais";

/** Quantas voltas se leem (cada uma é um download): as mais rápidas da sessão. */
export const MAX_VOLTAS_PEDAIS = 5;
/** Só voltas de ritmo: até 105 % da melhor (fora as de saída, arrefecimento e tráfego). */
const RITMO = 1.05;

type Volta = {
  id: string; valida: boolean; tempo_ms: number | null; ficheiro_storage?: string | null;
  /** As medidas por curva de cada volta (a página já as leu). */
  corner_metrics: MedidaTroco[] | null;
};

export type ResultadoPedais =
  | { tipo: "ok"; analise: AnalisePedais }
  | { tipo: "semVoltas" }
  | { tipo: "falhou" };

/** Pedais e volante nas voltas válidas mais rápidas desta sessão (com o ficheiro da
 *  telemetria, sem boxes nem flashbacks). As curvas são as da melhor ou, se ela não tiver medidas,
 *  as de outra volta da sessão (a numeração é a mesma). Se nenhuma volta tiver medidas, contam-se
 *  1, 2, 3… na própria volta, menos com os números oficiais (`oficiais`): aí ficam sem número,
 *  para não chamar 2 à curva 4. */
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
  const lidas = await Promise.all(boas.map((v) => lerFicheiro(supabase, v.ficheiro_storage ?? null).catch(() => null)));
  const ok = lidas.filter((v): v is NonNullable<typeof v> => !!v && v.amostras.length > 1 && !v.boxes && v.flashbacks === 0);
  if (ok.length === 0) {
    // Havia voltas mas nenhuma se leu (ou eram todas de boxes/flashback): diz-se, não se esconde.
    if (lidas.every((v) => v === null)) console.error("pedais: não foi possível ler nenhuma volta da sessão");
    return lidas.every((v) => v === null) ? { tipo: "falhou" } : { tipo: "semVoltas" };
  }
  const comprimento = Math.min(...ok.map((v) => v.comprimentoM));
  // As outras voltas, por ordem: as válidas, da mais rápida para a mais lenta, e depois as anuladas.
  const outras = voltas
    .filter((v) => v.id !== boas[0].id)
    .sort((a, b) => Number(b.valida) - Number(a.valida) || (a.tempo_ms ?? Infinity) - (b.tempo_ms ?? Infinity));
  const daSessao = trocosDaSessao(boas[0].corner_metrics ?? [], outras.map((v) => v.corner_metrics ?? []), comprimento);
  const curvas = daSessao.length || oficiais ? daSessao : trocosDetetados(ok[0].amostras, comprimento);
  return { tipo: "ok", analise: analisarPedais(ok.map((v) => v.amostras), curvas, chuva) };
}
