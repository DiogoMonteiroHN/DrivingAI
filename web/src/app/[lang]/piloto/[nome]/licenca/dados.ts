import { cache } from "react";
import { NOME_PUBLICO } from "@/lib/cartao";
import { supabaseServidor } from "@/lib/supabase";

export type Cartao = {
  nome_publico: string;
  nivel: string;
  pontos: number;
  seguranca: number | null;
  ritmo: number | null;
  consistencia: number | null;
  corridas_limpas: number;
  atualizado_em: string;
};

/** A licença pública deste nome (null se não existe ou não é pública). Uma leitura por
 *  pedido (a página, os metadados e a imagem partilham-na). */
export const lerCartao = cache(async (nome: string): Promise<Cartao | null> => {
  if (!NOME_PUBLICO.test(nome)) return null;
  const supabase = await supabaseServidor();
  if (!supabase) return null;
  const { data, error } = await supabase.rpc("cartao_licenca", { p_nome: nome });
  if (error || !Array.isArray(data) || data.length !== 1) return null;
  return data[0] as Cartao;
});
