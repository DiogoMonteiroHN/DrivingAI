"use server";

import { redirect } from "next/navigation";
import { DEFAULT_LOCALE, hasLocale } from "@/i18n/config";
import { supabaseServidor } from "@/lib/supabase";

/** Sair da conta neste browser e voltar ao início do site. */
export async function sair(dados: FormData) {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : DEFAULT_LOCALE;
  const supabase = await supabaseServidor();
  if (supabase) await supabase.auth.signOut({ scope: "local" });
  redirect(`/${lang}`);
}
