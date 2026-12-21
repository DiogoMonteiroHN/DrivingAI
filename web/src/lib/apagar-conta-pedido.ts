import "server-only";
import type { RespostaApagar } from "./apagar-conta";
import { supabaseServidor } from "./supabase";

/** Pede à função `apagar-conta` que apague a conta de quem tem a sessão. */
export async function chamarApagarConta(confirmacao: string): Promise<RespostaApagar> {
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  const supabase = await supabaseServidor();
  if (!url || !anon || !supabase) return { status: 503, corpo: null };
  const { data } = await supabase.auth.getSession();
  const token = data.session?.access_token;
  if (!token) return { status: 401, corpo: null };
  try {
    const r = await fetch(`${url}/functions/v1/apagar-conta`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify({ confirmacao }),
      // Muitos ficheiros demoram: dá tempo à função (ela pode repetir-se se for cortada).
      signal: AbortSignal.timeout(120_000),
      cache: "no-store",
    });
    return { status: r.status, corpo: (await r.json().catch(() => null)) as Record<string, unknown> | null };
  } catch (e) {
    // Cortado por tempo: a função pode ter ficado a meio (repete-se do que falta).
    if (e instanceof Error && e.name === "TimeoutError") return { status: 504, corpo: { erro: "ficheiros" } };
    return { status: 503, corpo: null };
  }
}
