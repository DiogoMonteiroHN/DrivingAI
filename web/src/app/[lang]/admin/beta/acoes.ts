"use server";

import { redirect } from "next/navigation";
import { FUSO, HTML_LANG, hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirSuperAdmin } from "@/lib/admin";
import { lerDecisao } from "@/lib/beta";
import {
  codigoConviteBeta, erroCriarConvite, lerNovoConvite, linkConviteBeta, mailtoConvite, preencher,
} from "@/lib/beta-convites";

function lingua(dados: FormData) {
  const l = String(dados.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
}

/** Aceitar (até uma data), recusar ou terminar. Fica no registo da beta (beta_registo). */
export async function decidirBeta(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const supabase = await exigirSuperAdmin();
  const v = lerDecisao(dados);
  if (!v) redirect(`/${lang}/admin/beta?erro=dados`);
  const { data, error } = await supabase.rpc("beta_decidir", { p_nome: v.nome, p_estado: v.estado, p_ate: v.ate });
  if (error) redirect(`/${lang}/admin/beta?erro=${error.message === "data" ? "data" : "geral"}`);
  redirect(`/${lang}/admin/beta?${data === true ? "ok=1" : "erro=nome"}`);
}

export async function marcarFeedbackVisto(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const id = Number(dados.get("id"));
  const supabase = await exigirSuperAdmin();
  if (!Number.isSafeInteger(id) || id < 1) redirect(`/${lang}/admin/beta?erro=geral#feedback`);
  const { error } = await supabase.rpc("beta_feedback_visto", { p_id: id });
  redirect(`/${lang}/admin/beta${error ? "?erro=geral" : ""}#feedback`);
}

export type EstadoNovoConvite =
  | { estado: "novo" }
  | { estado: "erro"; erro: string }
  | { estado: "criado"; email: string; link: string; assunto: string; corpo: string; mailto: string };

/** Convidar um e-mail (4.7). Devolve o link e a mensagem só desta vez (o código não fica
 *  guardado em lado nenhum, só o SHA-256 na base de dados). Nada é enviado: o Super Admin
 *  copia ou abre no seu programa de e-mail. */
export async function criarConviteBeta(_antes: EstadoNovoConvite, dados: FormData): Promise<EstadoNovoConvite> {
  const supabase = await exigirSuperAdmin();
  const v = lerNovoConvite(dados);
  if (!v) return { estado: "erro", erro: "dados" };
  const { data, error } = await supabase.rpc("beta_convidar", { p_email: v.email, p_lingua: v.lingua, p_ate: v.ate, p_dias: v.dias });
  const codigo = codigoConviteBeta(data);
  if (error || !codigo) return { estado: "erro", erro: erroCriarConvite(error?.message) };
  const link = linkConviteBeta(process.env.SITE_URL, v.lingua, codigo);
  const t = (await getDictionary(v.lingua)).publico.beta.convite.email;
  const dataLonga = (d: Date, fuso: string) => new Intl.DateTimeFormat(HTML_LANG[v.lingua], { dateStyle: "long", timeZone: fuso }).format(d);
  const corpo = preencher(t.corpo, {
    email: v.email,
    link,
    data: dataLonga(new Date(`${v.ate}T00:00:00Z`), "UTC"),
    validade: dataLonga(new Date(Date.now() + v.dias * 86_400_000), FUSO[v.lingua]),
  });
  return { estado: "criado", email: v.email, link, assunto: t.assunto, corpo, mailto: mailtoConvite(v.email, t.assunto, corpo) };
}

export async function revogarConviteBeta(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const id = Number(dados.get("id"));
  const supabase = await exigirSuperAdmin();
  if (!Number.isSafeInteger(id) || id < 1) redirect(`/${lang}/admin/beta?erro=geral#convites`);
  const { data, error } = await supabase.rpc("beta_convite_revogar", { p_id: id });
  redirect(`/${lang}/admin/beta?${error || data !== true ? "erro=geral" : "ok=revogado"}#convites`);
}
