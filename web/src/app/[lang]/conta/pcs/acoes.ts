"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { supabaseServidor } from "@/lib/supabase";

/** "Desligar" um PC: a base de dados apaga a sessão dele (só se for deste piloto). */
export async function desligarPc(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) redirect("/");
  const id = Number(dados.get("id"));
  const supabase = await supabaseServidor();
  if (!supabase || !Number.isSafeInteger(id) || id <= 0) redirect(`/${lang}/conta/pcs?erro=1`);
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) redirect(`/${lang}/entrar?seguinte=/${lang}/conta/pcs`);
  const { data: nivel } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  if (nivel?.currentLevel === "aal1" && nivel.nextLevel === "aal2") {
    redirect(`/${lang}/entrar/2fa?seguinte=/${lang}/conta/pcs`);
  }
  const { data, error } = await supabase.rpc("desligar_dispositivo", { p_id: id });
  redirect(`/${lang}/conta/pcs?${error || data !== true ? "erro=1" : "desligado=1"}`);
}
