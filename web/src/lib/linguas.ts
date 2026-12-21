import "server-only";
import { combinar, type LinguasDisponiveis, lerLinhas } from "./linguas-estado";

// Estado das línguas lido da tabela `public.linguas` (o Super Admin muda-o). Pedido sem sessão
// (a chave anon só vê as línguas em beta ou ativas, pela RLS), guardado 60 s por instância.
// Se a base de dados não responder, vale o estado do registo (`i18n/linguas.ts`).

const VALIDADE_MS = 60_000;
/** Depois de uma falha, volta a perguntar mais cedo (sem atrasar todas as páginas). */
const VALIDADE_FALHA_MS = 15_000;
let guardado: { ate: number; valor: LinguasDisponiveis } | null = null;

export async function linguasDisponiveis(): Promise<LinguasDisponiveis> {
  if (guardado && Date.now() < guardado.ate) return guardado.valor;
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  let linhas = null;
  if (url && anon) {
    try {
      const r = await fetch(`${url}/rest/v1/linguas?select=codigo,estado`, {
        headers: { apikey: anon, Authorization: `Bearer ${anon}` },
        signal: AbortSignal.timeout(2_000),
        cache: "no-store",
      });
      if (r.ok) linhas = lerLinhas(await r.json());
      else console.error("linguas: a base de dados respondeu", r.status);
    } catch {
      console.error("linguas: a base de dados não respondeu");
    }
  }
  const valor = combinar(linhas);
  guardado = { ate: Date.now() + (linhas ? VALIDADE_MS : VALIDADE_FALHA_MS), valor };
  return valor;
}
