import "server-only";
import { notFound, redirect } from "next/navigation";
import type { Locale } from "@/i18n/config";
import { supabaseServidor } from "./supabase";

/** Só o Super Admin, com 2FA feito nesta sessão (a base de dados volta a verificar tudo na
 *  RLS). Quem não é vê "não encontrado": a área nem se mostra. */
export async function exigirSuperAdmin(lang: Locale, aqui: string) {
  const supabase = await supabaseServidor();
  if (!supabase) notFound();
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) redirect(`/${lang}/entrar?seguinte=${encodeURIComponent(aqui)}`);
  const { data: nivel } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  if (nivel?.currentLevel !== "aal2") {
    if (nivel?.nextLevel === "aal2") redirect(`/${lang}/entrar/2fa?seguinte=${encodeURIComponent(aqui)}`);
    notFound();
  }
  const { data: admin } = await supabase.rpc("is_super_admin");
  if (admin !== true) notFound();
  return supabase;
}
