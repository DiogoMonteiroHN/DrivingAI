"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { lerInscricao } from "@/lib/beta";
import { codigoConviteBeta, estadoConvite } from "@/lib/beta-convites";
import { exigirConta } from "@/lib/conta";
import { supabaseServidor } from "@/lib/supabase";

function lingua(dados: FormData) {
  const l = String(dados.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
}

/** Aceitar o convite: consentimento e jogos como na inscrição. Quem confere o e-mail, a
 *  validade e o uso único é a base de dados (usar_convite_beta). */
export async function aceitarConviteBeta(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const codigo = codigoConviteBeta(dados.get("codigo"));
  if (!codigo) redirect(`/${lang}/beta`);
  const aqui = `/${lang}/beta/convite/${codigo}`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=geral`);
  const v = lerInscricao(dados);
  if (!v) redirect(`${aqui}?erro=dados`);
  const { data, error } = await conta.supabase.rpc("usar_convite_beta", {
    p_codigo: codigo, p_jogos: v.jogos, p_motivo: v.motivo, p_consinto: true,
  });
  if (error) redirect(`${aqui}?erro=${error.message === "jogos" || error.message === "motivo" || error.message === "consentimento" ? "dados" : "geral"}`);
  // Qualquer outro estado (usado, expirado, outro e-mail…) aparece na própria página.
  if (estadoConvite(data) === "aceite") redirect(`/${lang}/conta/beta?ok=convite`);
  redirect(aqui);
}

/** O convite é para outro e-mail: sair desta conta e voltar ao convite (para entrar com o
 *  e-mail certo). */
export async function sairParaConvite(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const codigo = codigoConviteBeta(dados.get("codigo"));
  const supabase = await supabaseServidor();
  if (supabase) await supabase.auth.signOut({ scope: "local" });
  redirect(codigo ? `/${lang}/beta/convite/${codigo}` : `/${lang}/beta`);
}
