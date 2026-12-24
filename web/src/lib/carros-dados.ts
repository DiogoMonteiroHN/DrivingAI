import "server-only";
import type { SupabaseClient } from "@supabase/supabase-js";
import { type CategoriaCerta, categoriaCertaPor, categoriaConfirmada } from "./carros";

// De que sessões se sabe mesmo a categoria do carro no F1 25 (a marca só existe desde a app 0.2.2).
// Lê-se com a sessão de quem pede: a RLS só deixa ver as próprias e as dos colegas feitas em equipa.

/** O máximo que a base de dados devolve de uma vez. */
const MAX_SESSOES = 1000;
/** Ids por pedido: com 200 no endereço, o pedido era recusado. */
const LOTE = 50;

/** Para as tabelas que juntam sessões (pista, carro e condição): em que linhas se sabe a categoria.
 *  Só as do piloto (`userId`) ou, sem ele, também as que vê dos colegas; `desde`: só a partir desse
 *  dia. Se a leitura falhar ou vier cheia, nenhum "f1" é certo. */
export async function lerCategoriaCerta(supabase: SupabaseClient, { userId, desde }: { userId?: string; desde?: string }): Promise<CategoriaCerta> {
  let q = supabase
    .from("sessions")
    .select("created_at, jogo, pista, carro, condicoes")
    .eq("jogo", "f1-25")
    .eq("carro", "f1")
    .or("condicoes->>curvas.is.null,condicoes->>curvas.neq.oficiais")
    .limit(MAX_SESSOES);
  if (userId) q = q.eq("user_id", userId);
  if (desde) q = q.gte("created_at", desde);
  const { data, error } = await q;
  if (error) console.error("carros: categoria das sessões não lida", error.message);
  return error || !data || data.length >= MAX_SESSOES ? () => false : categoriaCertaPor(data);
}

/** Destas voltas, as de uma sessão com a categoria confirmada. As que não se leem ficam de fora. */
export async function voltasDeCategoriaCerta(supabase: SupabaseClient, ids: string[]): Promise<Set<string>> {
  const unicos = [...new Set(ids)];
  const lotes = Array.from({ length: Math.ceil(unicos.length / LOTE) }, (_, i) => unicos.slice(i * LOTE, (i + 1) * LOTE));
  const lidas = await Promise.all(lotes.map((l) => supabase.from("laps").select("id, sessions!inner(jogo, carro, condicoes)").in("id", l)));
  const voltas = lidas.flatMap((r) => (r.data ?? []) as unknown as { id: string; sessions: { jogo: string; carro: string; condicoes: unknown } }[]);
  return new Set(voltas.filter((v) => categoriaConfirmada(v.sessions.jogo, v.sessions.carro, v.sessions.condicoes)).map((v) => v.id));
}
