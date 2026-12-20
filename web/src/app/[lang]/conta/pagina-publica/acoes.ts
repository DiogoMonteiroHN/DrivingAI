"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";
import { lerDefinicoes } from "@/lib/pagina-publica";

/** Guarda o que fica na página pública (só a linha do próprio: a RLS de
 *  public_profile_settings só deixa escrever a da própria conta). */
export async function guardarPaginaPublica(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const aqui = `/${lang}/conta/pagina-publica`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=1`);
  const { data: minhas, error: e1 } = await conta.supabase.rpc("minhas_pistas");
  if (e1) redirect(`${aqui}?erro=1`);
  const permitidas = new Set(((minhas ?? []) as { pista: string }[]).map((p) => p.pista));
  const def = lerDefinicoes(dados, permitidas);
  const { error } = await conta.supabase
    .from("public_profile_settings")
    .upsert({ user_id: conta.user.id, ...def }, { onConflict: "user_id" });
  redirect(`${aqui}?${error ? "erro=1" : "guardado=1"}`);
}
