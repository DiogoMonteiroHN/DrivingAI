import "server-only";
// Cartões de feitos (4.3): os feitos do próprio, calculados no servidor a partir dos dados
// dele (licença, programas de treino concluídos, primeiros lugares em rondas fechadas). O
// cartão só se gera quando ele o pede; nada fica público.
import { idRonda } from "./feitos-id";
import { grelhaMicrosetores } from "./microsetores";
import { estadoProgramas, type IdPrograma } from "./programas";
import { programasDaBase, sessoesParaProgramas } from "./programas-dados";
import type { supabaseServidor } from "./supabase";

type Cliente = NonNullable<Awaited<ReturnType<typeof supabaseServidor>>>;

export type FeitoDados =
  | { tipo: "licenca"; id: "nivel"; nivel: string }
  | { tipo: "programa"; id: IdPrograma; pista: string; jogo: string }
  | { tipo: "ronda"; id: string; campeonato: string; numero: number; pista: string; jogo: string };

/** Os feitos do piloto, ou null se não foi possível ler. */
export async function meusFeitos(supabase: Cliente, userId: string): Promise<FeitoDados[] | null> {
  const [lic, sessoes, rondas, daBase] = await Promise.all([
    supabase.from("licenses").select("nivel").eq("user_id", userId).maybeSingle(),
    sessoesParaProgramas(supabase, userId),
    supabase.rpc("meus_primeiros_lugares"),
    programasDaBase(supabase),
  ]);
  if (lic.error || sessoes === null || rondas.error) return null;
  const feitos: FeitoDados[] = [];
  // O nível de partida (kart) não é um feito.
  if (lic.data?.nivel && lic.data.nivel !== "kart") feitos.push({ tipo: "licenca", id: "nivel", nivel: lic.data.nivel as string });
  for (const e of estadoProgramas(sessoes, grelhaMicrosetores, daBase)) {
    if (e.feito) feitos.push({ tipo: "programa", id: e.id, pista: e.feito.pista, jogo: e.feito.jogo });
  }
  for (const r of (rondas.data ?? []) as { campeonato_id: number; numero: number; campeonato: string; jogo: string; pista: string }[]) {
    feitos.push({ tipo: "ronda", id: idRonda(r.campeonato_id, r.numero), campeonato: r.campeonato, numero: r.numero, pista: r.pista, jogo: r.jogo });
  }
  return feitos;
}
