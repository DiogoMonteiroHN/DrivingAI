import "server-only";
import type { DadosEmpresa } from "@/legal/tipos";
import { supabaseServidor } from "./supabase";

type Linha = { nome: string; nif: string; morada: string; email: string; email_privacidade: string; ral: string };

/** Dados da empresa para as páginas legais (Super Admin → Dados da empresa). O que faltar
 *  (ou se a leitura falhar) aparece como marcador visível ([NOME DA EMPRESA], …). */
export async function dadosEmpresa(): Promise<DadosEmpresa> {
  const supabase = await supabaseServidor();
  if (!supabase) return {};
  const { data, error } = await supabase
    .from("empresa")
    .select("nome, nif, morada, email, email_privacidade, ral")
    .maybeSingle();
  if (error || !data) return {};
  const l = data as Linha;
  return { EMPRESA: l.nome, NIF: l.nif, MORADA: l.morada, EMAIL: l.email, EMAIL_PRIVACIDADE: l.email_privacidade, RAL: l.ral };
}
