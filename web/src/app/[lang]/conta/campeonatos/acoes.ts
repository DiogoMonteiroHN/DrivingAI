"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { lerMotivo } from "@/lib/campeonatos";
import { exigirConta } from "@/lib/conta";

const ler = (dados: FormData) => {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const id = Number(dados.get("campeonato"));
  return { lang, id: Number.isSafeInteger(id) && id > 0 ? id : null };
};

/** Entra no campeonato: a base de dados confirma o país da morada, o nível e o calendário. */
export async function entrarCampeonato(dados: FormData): Promise<void> {
  const { lang, id } = ler(dados);
  const base = `/${lang}/conta/campeonatos`;
  if (id === null) redirect(base);
  const aqui = `${base}?id=${id}`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}&erro=entrar`);
  const { data, error } = await conta.supabase.rpc("entrar_campeonato", { p_id: id });
  const motivo = lerMotivo(data);
  if (error || !motivo) redirect(`${aqui}&erro=entrar`);
  redirect(motivo === "ok" ? `${aqui}#participar` : `${aqui}&motivo=${motivo}#participar`);
}

/** Sai do campeonato: deixa de aparecer nas classificações (as voltas ficam na conta). */
export async function sairCampeonato(dados: FormData): Promise<void> {
  const { lang, id } = ler(dados);
  const base = `/${lang}/conta/campeonatos`;
  if (id === null) redirect(base);
  const aqui = `${base}?id=${id}`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}&erro=sair`);
  const { error } = await conta.supabase.from("campeonato_participantes").delete()
    .eq("campeonato_id", id).eq("user_id", conta.user.id);
  redirect(error ? `${aqui}&erro=sair` : `${aqui}#participar`);
}
