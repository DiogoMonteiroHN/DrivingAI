import "server-only";
import { redirect } from "next/navigation";
import type { Locale } from "@/i18n/config";
import { supabaseServidor } from "./supabase";

/** Área "conta": precisa de sessão, e do 2FA a quem o tem. Sem Supabase configurado: null. */
export async function exigirConta(lang: Locale, aqui: string) {
  const supabase = await supabaseServidor();
  if (!supabase) return null;
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) redirect(`/${lang}/entrar?seguinte=${encodeURIComponent(aqui)}`);
  const { data: nivel } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  if (nivel?.currentLevel === "aal1" && nivel.nextLevel === "aal2") {
    redirect(`/${lang}/entrar/2fa?seguinte=${encodeURIComponent(aqui)}`);
  }
  // Conta criada mas registo por acabar (sem perfil): acabar primeiro.
  const { data: perfil, error } = await supabase.from("profiles").select("id").eq("id", u.user.id).maybeSingle();
  if (!error && !perfil) redirect(`/${lang}/registo`);
  return { supabase, user: u.user };
}
