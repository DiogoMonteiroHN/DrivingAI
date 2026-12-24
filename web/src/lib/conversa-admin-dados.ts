import "server-only";
import type { RespostaConversa } from "./conversa-admin";
import { supabaseServidor } from "./supabase";

/** Chama a função `chamada` do Supabase com a sessão do Super Admin (ela volta a confirmar que é ele,
 *  com o 2FA). A chave da ElevenLabs só existe do lado de lá. status 0 = sem resposta a tempo. */
export async function pedirConversaAdmin(corpo: Record<string, unknown>, limite = 12_000): Promise<RespostaConversa> {
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  const supabase = await supabaseServidor();
  if (!url || !anon || !supabase) return { status: 503, corpo: null };
  const { data } = await supabase.auth.getSession();
  const token = data.session?.access_token;
  if (!token) return { status: 401, corpo: null };
  try {
    const r = await fetch(`${url}/functions/v1/chamada`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify(corpo),
      signal: AbortSignal.timeout(limite),
      cache: "no-store",
    });
    return { status: r.status, corpo: (await r.json().catch(() => null)) as Record<string, unknown> | null };
  } catch {
    return { status: 0, corpo: null };
  }
}
