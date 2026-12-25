/** A conversa e as decisões guardadas de um debrief, com a sessão do piloto (RLS). Sem Next: corre
 *  nos testes (node --test). */
import type { Decisao, Mensagem } from "./debrief.ts";
import { ESPECIALISTAS } from "./equipa-sessao.ts";
import type { ClienteConfirmado as Cliente } from "./supabase-cliente.ts";

/** Quantas mensagens se leem: com a conversa por voz, um debrief pode ter muito mais do que isto. */
export const MAX_LIDAS = 100;
/** Uma coluna que ainda não existe: do Postgres, ou da PostgREST quando não a tem na cache. */
const SEM_COLUNA = new Set(["42703", "PGRST204"]);

type Linha = { id: number; papel: Mensagem["papel"]; texto: string; origem?: unknown; especialista?: unknown };

/** As mensagens mais recentes (as mais antigas primeiro, como se leem) e as decisões. O que foi
 *  dito por voz vem com `origem` e com quem o disse. */
export async function lerDebrief(supabase: Cliente, sessao: string): Promise<{ mensagens: Mensagem[]; decisoes: Decisao[] } | null> {
  const ler = (colunas: string) =>
    supabase.from("debrief_mensagens").select(colunas).eq("session_id", sessao).order("id", { ascending: false }).limit(MAX_LIDAS);
  const [primeira, d] = await Promise.all([
    ler("id, papel, texto, origem, especialista"),
    supabase.from("debrief_decisoes").select("tipo, texto").eq("session_id", sessao).order("id").limit(20),
  ]);
  // O site pode ir para o ar antes da migração 20261220059000: sem as colunas novas, é tudo escrito.
  const m = primeira.error && SEM_COLUNA.has(primeira.error.code) ? await ler("id, papel, texto") : primeira;
  if (m.error || d.error) return null;
  const mensagens = ((m.data ?? []) as unknown as Linha[]).reverse().map(({ id, papel, texto, origem, especialista }): Mensagem => ({
    id, papel, texto,
    ...(origem === "voz" ? { origem, especialista: ESPECIALISTAS.find((e) => e === especialista) ?? null } : {}),
  }));
  return { mensagens, decisoes: (d.data ?? []) as Decisao[] };
}
