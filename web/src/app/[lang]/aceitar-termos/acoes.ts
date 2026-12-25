"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { VERSAO_LEGAL, viuVersaoAtual } from "@/legal/tipos";
import { exigirSessao } from "@/lib/conta";
import { caminhoSeguinte } from "@/lib/seguinte";

/** Guarda a aceitação dos Termos e da Política de Privacidade (versão e data) e segue. */
export async function aceitarTermos(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) redirect("/pt");
  const seguinte = caminhoSeguinte(lang, String(dados.get("seguinte") ?? ""));
  const volta = `/${lang}/aceitar-termos?seguinte=${encodeURIComponent(seguinte)}`;
  if (dados.get("aceito") !== "1") redirect(`${volta}&erro=falta`);
  // O texto mudou com a página aberta: volta a ela, que já mostra o novo.
  if (!viuVersaoAtual(dados)) redirect(volta);
  const s = await exigirSessao(lang, `/${lang}/aceitar-termos`);
  if (!s) redirect(`${volta}&erro=guardar`);
  const { error } = await s.supabase.rpc("aceitar_termos", { p_versao: VERSAO_LEGAL });
  if (error) redirect(error.code === "42501" ? `/${lang}/entrar` : `${volta}&erro=guardar`);
  redirect(seguinte === `/${lang}` ? `/${lang}/conta` : seguinte);
}
