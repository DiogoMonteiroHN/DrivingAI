"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSessao } from "@/lib/conta";

/** "Desligar" um PC, ou tirar da lista um que já não está ligado (`tirar`, só muda a frase do fim): a base
 *  de dados tira-o da conta e apaga a sessão dele, se ainda houver (só se for deste piloto). */
export async function desligarPc(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) redirect("/");
  const id = Number(dados.get("id"));
  const s = await exigirSessao(lang, `/${lang}/conta/pcs`);
  if (!s || !Number.isSafeInteger(id) || id <= 0) redirect(`/${lang}/conta/pcs?erro=1`);
  const { data, error } = await s.supabase.rpc("desligar_dispositivo", { p_id: id });
  redirect(`/${lang}/conta/pcs?${error || data !== true ? "erro=1" : dados.get("tirar") ? "tirado=1" : "desligado=1"}`);
}
