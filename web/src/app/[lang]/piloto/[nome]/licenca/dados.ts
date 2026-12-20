import { cache } from "react";
import { nomeDoEndereco } from "@/lib/cartao";
import { supabaseServidor } from "@/lib/supabase";

export type Cartao = {
  nome_publico: string;
  nivel: string;
  pontos: number;
  seguranca: number | null;
  ritmo: number | null;
  consistencia: number | null;
  corridas_limpas: number;
};

/** A licença pública deste nome (o do endereço, por descodificar ou não; null se não existe
 *  ou não é pública). Uma leitura por pedido (a página, os metadados e a imagem). */
export const lerCartao = cache(async (doEndereco: string): Promise<Cartao | null> => {
  const nome = nomeDoEndereco(doEndereco);
  if (!nome) return null;
  const supabase = await supabaseServidor();
  if (!supabase) return null;
  const { data, error } = await supabase.rpc("cartao_licenca", { p_nome: nome });
  if (error || !Array.isArray(data) || data.length !== 1) return null;
  return data[0] as Cartao;
});
