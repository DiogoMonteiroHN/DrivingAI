"use server";

import { revalidatePath } from "next/cache";
import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";

const MAX: Record<string, number> = { nome: 160, nif: 40, morada: 300, email: 254, email_privacidade: 254, ral: 300 };

/** Guarda os dados da empresa (a base de dados volta a confirmar o Super Admin com 2FA e
 *  valida cada campo). As páginas legais passam a mostrá-los logo. */
export async function definirEmpresa(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const l = hasLocale(lang) ? lang : "pt";
  const supabase = await exigirSuperAdmin();
  const v = (k: string) => String(dados.get(k) ?? "").trim().slice(0, MAX[k]);
  const { error } = await supabase.rpc("definir_empresa", {
    p_nome: v("nome"), p_nif: v("nif"), p_morada: v("morada"),
    p_email: v("email"), p_email_privacidade: v("email_privacidade"), p_ral: v("ral"),
  });
  if (!error) for (const doc of ["termos", "privacidade", "cookies"]) revalidatePath(`/[lang]/${doc}`, "page");
  redirect(`/${l}/admin/empresa?${error ? "erro=1" : "ok=1"}`);
}
