"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { lerDecisao } from "@/lib/beta";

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
