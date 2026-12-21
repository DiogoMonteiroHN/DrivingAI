"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";
import { lerFeedback, lerInscricao } from "@/lib/beta";

function lingua(dados: FormData) {
  const l = String(dados.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
}

/** Inscrição na beta (precisa do consentimento marcado; a base de dados volta a validar). */
export async function inscreverBeta(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const aqui = `/${lang}/conta/beta`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=geral`);
  const v = lerInscricao(dados);
  if (!v) redirect(`${aqui}?erro=inscricao`);
  const { error } = await conta.supabase.rpc("inscrever_beta", { p_jogos: v.jogos, p_motivo: v.motivo, p_consinto: true });
  redirect(`${aqui}?${error ? "erro=geral" : "ok=inscrito"}`);
}

/** Sair da beta: apaga a inscrição (o acesso às funções pagas da beta acaba logo). */
export async function sairBeta(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const aqui = `/${lang}/conta/beta`;
  const conta = await exigirConta(lang, aqui);
  if (!conta || dados.get("confirmo") !== "1") redirect(`${aqui}?erro=confirmar`);
  const { error } = await conta.supabase.rpc("sair_beta");
  redirect(`${aqui}?${error ? "erro=geral" : "ok=saiu"}`);
}

const ERROS_FEEDBACK: Record<string, string> = { fora: "fora", muitos: "muitos", area: "feedback", texto: "feedback" };

export async function enviarFeedback(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const aqui = `/${lang}/conta/beta`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=geral`);
  const v = lerFeedback(dados);
  if (!v) redirect(`${aqui}?erro=feedback#feedback`);
  const { error } = await conta.supabase.rpc("enviar_feedback_beta", { p_area: v.area, p_texto: v.texto });
  if (error) redirect(`${aqui}?erro=${ERROS_FEEDBACK[error.message] ?? "geral"}#feedback`);
  redirect(`${aqui}?ok=feedback#feedback`);
}
