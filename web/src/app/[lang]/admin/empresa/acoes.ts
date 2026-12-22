"use server";

import { revalidateTag } from "next/cache";
import { exigirSuperAdmin } from "@/lib/admin";
import { ETIQUETA_EMPRESA } from "@/lib/empresa";
import { type CampoForm, CAMPOS_FORM, validarEmpresa } from "@/lib/empresa-validar";

export type EstadoEmpresa = { ok?: boolean; erro?: CampoForm | "guardar"; valores?: Record<string, string> };

/** Guarda os dados da empresa: valida aqui campo a campo (a base de dados volta a validar e a
 *  confirmar o Super Admin com 2FA). Num erro, o que se escreveu fica no formulário. */
export async function definirEmpresa(_antes: EstadoEmpresa, dados: FormData): Promise<EstadoEmpresa> {
  const supabase = await exigirSuperAdmin();
  const { valores, erro } = validarEmpresa(Object.fromEntries(CAMPOS_FORM.map((k) => [k, dados.get(k)])));
  if (erro) return { erro, valores };
  const { error } = await supabase.rpc("definir_empresa", {
    p_nome: valores.nome, p_nif: valores.nif, p_morada: valores.morada,
    p_email: valores.email, p_email_privacidade: valores.email_privacidade, p_ral: valores.ral, p_telefone: valores.telefone,
  });
  if (error) return { erro: "guardar", valores };
  // As páginas legais leem de uma cache: renovar já.
  revalidateTag(ETIQUETA_EMPRESA, { expire: 0 });
  return { ok: true, valores };
}
