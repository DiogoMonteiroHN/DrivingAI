"use server";

import { exigirSuperAdmin } from "@/lib/admin";
import { erroAdmin, termoPesquisa, type Resultado } from "@/lib/admin-paises-utilizadores";

// Super Admin → Utilizadores: pesquisa por ação do servidor (POST), para o e-mail pesquisado
// nunca ir no endereço (histórico do browser, registos de acesso). A base de dados volta a
// confirmar o Super Admin com 2FA, valida o texto, limita os pedidos e regista a pesquisa.

export type EstadoPesquisa = {
  resultados: Resultado[] | null;
  erro?: "limite" | "invalido" | "geral";
};

export async function pesquisar(_anterior: EstadoPesquisa, dados: FormData): Promise<EstadoPesquisa> {
  const supabase = await exigirSuperAdmin();
  const termo = termoPesquisa(dados.get("termo"));
  if (!termo) return { resultados: null, erro: "invalido" };
  const { data, error } = await supabase.rpc("admin_pesquisar_utilizadores", { p_termo: termo });
  if (error) return { resultados: null, erro: erroAdmin(error.code) };
  return { resultados: (data ?? []) as Resultado[] };
}
