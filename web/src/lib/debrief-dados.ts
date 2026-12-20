import "server-only";
import type { Decisao, Mensagem } from "./debrief";
import type { supabaseServidor } from "./supabase";

type Cliente = NonNullable<Awaited<ReturnType<typeof supabaseServidor>>>;

/** A conversa e as decisões guardadas de uma sessão (RLS: só as do próprio). */
export async function lerDebrief(supabase: Cliente, sessao: string): Promise<{ mensagens: Mensagem[]; decisoes: Decisao[] } | null> {
  const [m, d] = await Promise.all([
    supabase.from("debrief_mensagens").select("id, papel, texto").eq("session_id", sessao).order("id").limit(100),
    supabase.from("debrief_decisoes").select("tipo, texto").eq("session_id", sessao).order("id").limit(20),
  ]);
  if (m.error || d.error) return null;
  return { mensagens: (m.data ?? []) as Mensagem[], decisoes: (d.data ?? []) as Decisao[] };
}
