"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { caminhoSeguinte } from "@/lib/seguinte";
import { supabaseServidor } from "@/lib/supabase";

/** Troca o link do e-mail por uma sessão (cookies) — só quando o piloto carrega em
 *  "Continuar" (POST): os verificadores de links dos e-mails, que abrem o link (GET), não
 *  o gastam, e ninguém é metido na conta de outro só por abrir um link. */
export async function confirmarEntrada(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) redirect("/");
  const hash = String(dados.get("token_hash") ?? "");
  const supabase = await supabaseServidor();
  if (supabase && /^(pkce_)?[0-9a-f]{20,128}$/i.test(hash)) {
    const { error } = await supabase.auth.verifyOtp({ token_hash: hash, type: "email" });
    if (!error) redirect(caminhoSeguinte(lang, String(dados.get("seguinte") ?? "")));
  }
  redirect(`/${lang}/entrar?erro=link`);
}
