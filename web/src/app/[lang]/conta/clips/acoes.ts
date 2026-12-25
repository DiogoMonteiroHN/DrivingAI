"use server";

import { redirect } from "next/navigation";
import { hasLocale, type Locale } from "@/i18n/config";
import { caminhoClip, eUuid } from "@/lib/clips";
import { exigirSessao } from "@/lib/conta";

async function contaOuSair(lang: Locale) {
  const s = await exigirSessao(lang, `/${lang}/conta/clips`);
  if (!s) redirect(`/${lang}/conta/clips?erro=1`);
  return { supabase: s.supabase, userId: s.user.id };
}

/** Apagar um clip: primeiro o ficheiro (só o próprio, pela regra do Storage), depois a linha
 *  (a base de dados recusa apagar a linha enquanto o ficheiro existir). O espaço usado
 *  conta os ficheiros, por isso só liberta quando o ficheiro sai. */
export async function apagarClip(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) redirect("/");
  const id = dados.get("id");
  const { supabase, userId } = await contaOuSair(lang);
  const caminho = eUuid(id) ? caminhoClip(userId, id) : null;
  if (!caminho) redirect(`/${lang}/conta/clips?erro=1`);
  const { error: e1 } = await supabase.storage.from("clips").remove([caminho]);
  if (e1) redirect(`/${lang}/conta/clips?erro=1`);
  const { data, error } = await supabase.rpc("apagar_clip", { p_id: id });
  redirect(`/${lang}/conta/clips?${error || data !== true ? "erro=1" : "apagado=1"}`);
}

/** Marcar ou desmarcar como favorito. */
export async function favoritoClip(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) redirect("/");
  const id = dados.get("id");
  const favorito = dados.get("favorito") === "1";
  const { supabase } = await contaOuSair(lang);
  if (!eUuid(id)) redirect(`/${lang}/conta/clips?erro=1`);
  const { data, error } = await supabase.rpc("marcar_clip_favorito", { p_id: id, p_favorito: favorito });
  redirect(`/${lang}/conta/clips${error || data !== true ? "?erro=1" : ""}`);
}
