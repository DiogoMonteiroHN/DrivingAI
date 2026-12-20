"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";

const lingua = (dados: FormData) => {
  const l = String(dados.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
};

/** Entra no desafio desta semana (ou muda a escolha de mostrar o país). A base de dados só
 *  aceita o desafio que está a correr. */
export async function entrarDesafio(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const aqui = `/${lang}/conta/desafio-semanal`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=entrar`);
  const id = Number(dados.get("desafio"));
  if (!Number.isSafeInteger(id) || id <= 0) redirect(`${aqui}?erro=entrar`);
  const { data, error } = await conta.supabase.rpc("entrar_desafio_semanal", {
    p_desafio: id,
    p_mostrar_pais: dados.get("mostrar_pais") === "1",
  });
  redirect(error || data !== true ? `${aqui}?erro=entrar` : `${aqui}#participar`);
}

/** Sai do desafio: deixa de aparecer na classificação (as voltas ficam na conta). */
export async function sairDesafio(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const aqui = `/${lang}/conta/desafio-semanal`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=sair`);
  const id = Number(dados.get("desafio"));
  if (!Number.isSafeInteger(id) || id <= 0) redirect(`${aqui}?erro=sair`);
  const { error } = await conta.supabase
    .from("desafio_participantes")
    .delete()
    .eq("desafio_id", id)
    .eq("user_id", conta.user.id);
  redirect(error ? `${aqui}?erro=sair` : `${aqui}#participar`);
}
