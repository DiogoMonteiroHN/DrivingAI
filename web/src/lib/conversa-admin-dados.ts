import "server-only";
import type { RespostaConversa } from "./conversa-admin";
import type { ClienteConfirmado } from "./supabase-cliente";

/** Chama a função `chamada` do Supabase com a sessão do Super Admin (ela volta a confirmar que é ele,
 *  com o 2FA). A chave da ElevenLabs só existe do lado de lá. status 0 = sem resposta a tempo. */
export async function pedirConversaAdmin(supabase: ClienteConfirmado, corpo: Record<string, unknown>, limite = 12_000): Promise<RespostaConversa> {
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  if (!url || !anon) return { status: 503, corpo: null };
  try {
    const r = await fetch(`${url}/functions/v1/chamada`, {
      method: "POST",
      headers: { Authorization: `Bearer ${supabase.tokenConfirmado}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify(corpo),
      signal: AbortSignal.timeout(limite),
      cache: "no-store",
    });
    return { status: r.status, corpo: (await r.json().catch(() => null)) as Record<string, unknown> | null };
  } catch {
    return { status: 0, corpo: null };
  }
}
