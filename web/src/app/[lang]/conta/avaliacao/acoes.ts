"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { lerAvaliacao } from "@/lib/avaliacao";
import { exigirConta } from "@/lib/conta";

const lingua = (dados: FormData) => {
  const l = String(dados.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
};

/** Guarda a avaliação. Os números da melhoria são calculados pela base de dados. */
export async function guardarAvaliacao(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const aqui = `/${lang}/conta/avaliacao`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=guardar`);
  const v = lerAvaliacao(dados.get("estrelas"), dados.get("frase"), dados.get("mostrar"));
  if (!v) redirect(`${aqui}?erro=estrelas`);
  const { data, error } = await conta.supabase.rpc("guardar_avaliacao", {
    p_estrelas: v.estrelas, p_frase: v.frase, p_mostrar: v.mostrar,
  });
  redirect(error || data !== true ? `${aqui}?erro=guardar` : `${aqui}?ok=1`);
}

/** "Agora não": volta a pedir daqui a uns dias. Não bloqueia nada. */
export async function adiarAvaliacao(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const conta = await exigirConta(lang, `/${lang}/conta/avaliacao`);
  if (conta) await conta.supabase.rpc("adiar_avaliacao");
  redirect(`/${lang}/conta`);
}
