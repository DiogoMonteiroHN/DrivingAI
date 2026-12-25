// Pagamentos (passo 4.1): o servidor do site chama a função `pagamentos` do Supabase com o
// JWT do piloto. As chaves do Stripe ficam só nos segredos dessa função; aqui não há nenhuma.
import type { ClienteConfirmado } from "./supabase-cliente";

export type RespostaPagamentos = { status: number; corpo: Record<string, unknown> | null };

/** Multibanco e MB WAY (função `pagamentos-referencia`; as chaves estão no Vault). */
export const chamarReferencia = (supabase: ClienteConfirmado, corpo: Record<string, unknown>) => chamar(supabase, "pagamentos-referencia", corpo);
export const chamarPagamentos = (supabase: ClienteConfirmado, corpo: Record<string, unknown>) => chamar(supabase, "pagamentos", corpo);

/** Faturas no Vendus ou no Moloni (só Super Admin). Demora mais: são vários pedidos ao programa. */
export const chamarFaturacao = (supabase: ClienteConfirmado, corpo: Record<string, unknown>) => chamar(supabase, "faturacao", corpo, 55_000);

async function chamar(supabase: ClienteConfirmado, funcao: "pagamentos" | "pagamentos-referencia" | "faturacao", corpo: Record<string, unknown>, limite = 20_000): Promise<RespostaPagamentos> {
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  if (!url || !anon) return { status: 503, corpo: null };
  try {
    const r = await fetch(`${url}/functions/v1/${funcao}`, {
      method: "POST",
      headers: { Authorization: `Bearer ${supabase.tokenConfirmado}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify(corpo),
      signal: AbortSignal.timeout(limite),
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
  if (["em_preparacao", "ja_tem", "lugar_equipa", "pais", "sem_cliente", "muitas", "perfil", "telemovel", "fornecedor", "metodo", "preco"].includes(e)) return e;
  if (e === "sem_perfil") return "perfil";
  if (r.status === 401) return "sessao";
  return "falhou";
}
