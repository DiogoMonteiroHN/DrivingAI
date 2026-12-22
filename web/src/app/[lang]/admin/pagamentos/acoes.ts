"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";

/** Marca uma anomalia de pagamento como resolvida (o reembolso ou a correção faz-se no Stripe). */
export async function resolverAnomalia(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const id = Number(dados.get("id"));
  const supabase = await exigirSuperAdmin();
  if (!Number.isSafeInteger(id) || id < 1) redirect(`/${lang}/admin/pagamentos?erro=1`);
  const { error } = await supabase.rpc("resolver_anomalia_pagamento", { p_id: id });
  redirect(`/${lang}/admin/pagamentos${error ? "?erro=1" : ""}`);
}

/** Acaba já o plano de uma compra por Multibanco/MB WAY (o dinheiro devolve-se no fornecedor). */
export async function terminarPlanoCaso(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const id = String(dados.get("id") ?? "");
  const supabase = await exigirSuperAdmin();
  if (dados.get("confirmo") !== "sim" || !/^LM[0-9A-F]{12}$/.test(id)) redirect(`/${lang}/admin/pagamentos?erro=confirmar`);
  const { data, error } = await supabase.rpc("terminar_plano_referencia", { p_id: id });
  redirect(`/${lang}/admin/pagamentos?${error ? "erro=1" : data === "ok" ? "ok=terminado" : "erro=vigor"}`);
}

/** Regista o número da fatura emitida no programa de faturação (vazio: tira, se foi engano). */
export async function guardarNumeroFatura(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const supabase = await exigirSuperAdmin();
  const { data, error } = await supabase.rpc("marcar_fatura_referencia", {
    p_id: String(dados.get("id") ?? "").slice(0, 20), p_numero: String(dados.get("numero") ?? "").slice(0, 80),
  });
  redirect(`/${lang}/admin/pagamentos${error?.code === "23505" ? "?erro=numero" : error || data !== true ? "?erro=1" : ""}#faturas`);
}
