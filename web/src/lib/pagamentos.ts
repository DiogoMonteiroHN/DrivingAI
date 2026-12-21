// Pagamentos (passo 4.1): o servidor do site chama a função `pagamentos` do Supabase com o
// JWT do piloto. As chaves do Stripe ficam só nos segredos dessa função; aqui não há nenhuma.
import { supabaseServidor } from "./supabase";

export type RespostaPagamentos = { status: number; corpo: Record<string, unknown> | null };

export async function chamarPagamentos(corpo: Record<string, unknown>): Promise<RespostaPagamentos> {
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  const supabase = await supabaseServidor();
  if (!url || !anon || !supabase) return { status: 503, corpo: null };
  const { data } = await supabase.auth.getSession();
  const token = data.session?.access_token;
  if (!token) return { status: 401, corpo: null };
  try {
    const r = await fetch(`${url}/functions/v1/pagamentos`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify(corpo),
      signal: AbortSignal.timeout(20_000),
      cache: "no-store",
    });
    return { status: r.status, corpo: (await r.json().catch(() => null)) as Record<string, unknown> | null };
  } catch {
    return { status: 503, corpo: null };
  }
}

/** Erro da função → chave de mensagem na página. */
export function erroPagamento(r: RespostaPagamentos): string {
  const e = typeof r.corpo?.erro === "string" ? r.corpo.erro : "";
  if (["em_preparacao", "ja_tem", "lugar_equipa", "pais", "sem_cliente", "muitas", "perfil"].includes(e)) return e;
  if (r.status === 401) return "sessao";
  return "falhou";
}
