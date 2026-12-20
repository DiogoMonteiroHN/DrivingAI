"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";

/** Torna a licença pública ou privada (só a do próprio: a RLS de public_profile_settings
 *  só deixa escrever a linha da própria conta). */
export async function mudarLicencaPublica(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const publica = dados.get("publica") === "1";
  const conta = await exigirConta(lang, `/${lang}/conta/licenca`);
  if (!conta) redirect(`/${lang}/conta/licenca?erro=partilhar`);
  const { error } = await conta.supabase
    .from("public_profile_settings")
    .upsert({ user_id: conta.user.id, mostrar_licenca: publica }, { onConflict: "user_id" });
  redirect(`/${lang}/conta/licenca${error ? "?erro=partilhar" : ""}#partilhar`);
}
