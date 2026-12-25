import "server-only";
import type { ClienteConfirmado } from "./supabase-cliente";

/** Pede à função `corrigir-morada` (servidor do Supabase) que corrija a morada de quem tem a
 *  sessão. O país não vai: a função usa o guardado. */
export async function chamarCorrigirMorada(supabase: ClienteConfirmado, morada: Record<string, string>): Promise<{ status: number; corpo: Record<string, unknown> | null }> {
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  if (!url || !anon) return { status: 503, corpo: null };
  try {
    const r = await fetch(`${url}/functions/v1/corrigir-morada`, {
      method: "POST",
      headers: { Authorization: `Bearer ${supabase.tokenConfirmado}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify({ morada }),
      signal: AbortSignal.timeout(20_000),
      cache: "no-store",
    });
    return { status: r.status, corpo: (await r.json().catch(() => null)) as Record<string, unknown> | null };
  } catch {
    return { status: 503, corpo: null };
  }
}
