"use server";

import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { chamarFaturacao, type RespostaPagamentos } from "@/lib/pagamentos";
import { COOKIE_MOLONI } from "./programas";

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
  redirect(`/${lang}/admin/pagamentos${error?.code === "23505" ? "?erro=numero" : error ? "?erro=1" : data !== true ? "?erro=numero_preso" : ""}#faturas`);
}

const inicio = async (dados: FormData) => {
  const l = String(dados.get("lang") ?? "");
  return { base: `/${hasLocale(l) ? l : "pt"}/admin/pagamentos`, supabase: await exigirSuperAdmin() };
};
const programaDe = (dados: FormData) => (dados.get("programa") === "vendus" || dados.get("programa") === "moloni" ? String(dados.get("programa")) : null);
/** Endereço com o erro da função e o motivo que o programa deu (curto; a função tira-lhe e-mails e números compridos). */
function comErro(base: string, r: RespostaPagamentos, ancora: string): string {
  const q = new URLSearchParams({ erro: typeof r.corpo?.erro === "string" ? r.corpo.erro : r.status === 503 ? "sem_resposta" : "1" });
  if (typeof r.corpo?.motivo === "string") q.set("motivo", r.corpo.motivo.slice(0, 200));
  return `${base}?${q}#${ancora}`;
}

/** Número de uma fatura de cartão emitida à mão (vazio: tira, se foi engano). */
export async function numeroFaturaCartao(dados: FormData): Promise<void> {
  const { base, supabase } = await inicio(dados);
  const { data, error } = await supabase.rpc("marcar_fatura_cartao", { p_id: String(dados.get("id") ?? "").slice(0, 260), p_numero: String(dados.get("numero") ?? "").slice(0, 80) });
  redirect(`${base}${error?.code === "23505" ? "?erro=numero" : error ? "?erro=1" : data !== true ? "?erro=numero_preso" : ""}#faturas-cartao`);
}

/** A fatura emitida daqui foi anulada no programa: fica o número da nova. */
export async function substituirFatura(dados: FormData): Promise<void> {
  const { base, supabase } = await inicio(dados);
  const id = String(dados.get("id") ?? "").slice(0, 260);
  const ancora = id.startsWith("in_") ? "faturas-cartao" : "faturas";
  if (dados.get("confirmo") !== "sim") redirect(`${base}?erro=confirmar_fatura#${ancora}`);
  const { data, error } = await supabase.rpc("substituir_fatura_anulada", { p_id: id, p_numero: String(dados.get("numero") ?? "").slice(0, 80) });
  redirect(`${base}?${error?.code === "23505" ? "erro=numero" : error ? "erro=1" : data !== true ? "erro=numero_igual" : "ok=trocada"}#${ancora}`);
}

/** Emite a fatura-recibo de um pagamento no programa ligado. */
export async function emitirFatura(dados: FormData): Promise<void> {
  const { base, supabase } = await inicio(dados);
  const id = String(dados.get("id") ?? "").slice(0, 260);
  const ancora = id.startsWith("in_") ? "faturas-cartao" : "faturas";
  if (dados.get("confirmo") !== "sim") redirect(`${base}?erro=confirmar_fatura#${ancora}`);
  const r = await chamarFaturacao(supabase, { acao: "emitir", id });
  if (r.status !== 200) redirect(comErro(base, r, ancora));
  const q = new URLSearchParams({ ok: "emitida", numero: String(r.corpo?.numero ?? "") });
  if (typeof r.corpo?.aviso === "string") q.set("aviso", r.corpo.aviso);
  redirect(`${base}?${q}#${ancora}`);
}

/** Guarda uma chave do Vendus ou do Moloni no Vault. Nunca volta ao browser nem ao endereço. */
export async function credencialPrograma(dados: FormData): Promise<void> {
  const { base, supabase } = await inicio(dados);
  const { error } = await supabase.rpc("definir_credencial_faturacao", {
    p_programa: programaDe(dados), p_campo: String(dados.get("campo") ?? ""), p_valor: String(dados.get("valor") ?? "").trim().slice(0, 300),
  });
  redirect(`${base}?${error ? "erro=credencial" : "ok=credencial"}#programas`);
}

/** Vai ao Moloni para o Super Admin entrar na conta dele; volta por /pt/admin/pagamentos/moloni. */
export async function ligarMoloni(dados: FormData): Promise<void> {
  const { base, supabase } = await inicio(dados);
  const r = await chamarFaturacao(supabase, { acao: "moloni_ligar" });
  const url = typeof r.corpo?.url === "string" ? r.corpo.url : "";
  if (r.status !== 200 || !url.startsWith("https://www.moloni.pt/")) redirect(comErro(base, r, "programas"));
  (await cookies()).set(COOKIE_MOLONI, "1", { httpOnly: true, secure: process.env.NODE_ENV === "production", sameSite: "lax", maxAge: 600, path: "/pt/admin/pagamentos/moloni" });
  redirect(url);
}

export async function guardarPrograma(dados: FormData): Promise<void> {
  const { base, supabase } = await inicio(dados);
  const programa = programaDe(dados);
  const iva = dados.get("iva");
  const opcoes: Record<string, string> = {};
  for (const k of ["caixa", "empresa", "serie", "imposto", "unidade", "prazo", "pag_multibanco", "pag_mbway", "pag_cartao"]) {
    const v = String(dados.get(k) ?? "");
    if (/^[0-9]{1,18}$/.test(v)) opcoes[k] = v;
  }
  const ligado = dados.get("ligado") === "sim";
  const { data, error } = await supabase.rpc("definir_programa_faturacao", { p_programa: programa, p_ligado: ligado, p_iva: iva === "normal" || iva === "isento" ? iva : null, p_opcoes: opcoes });
  if (error) redirect(`${base}?erro=${error.message.includes("faltam escolhas") ? "escolhas" : error.message.includes("por verificar") ? "por_verificar" : "1"}&programa=${programa ?? ""}#programas`);
  // Moloni com mais do que uma empresa: as outras listas só se leem depois de escolher a empresa.
  if (data === "escolher") redirect(`${base}?ok=empresa&programa=moloni#programas`);
  redirect(`${base}?ok=programa${programa === "moloni" && !opcoes.serie ? "&programa=moloni" : ""}#programas`);
}

export async function ensaiarPrograma(dados: FormData): Promise<void> {
  const { base, supabase } = await inicio(dados);
  const r = await chamarFaturacao(supabase, { acao: "ensaiar", programa: programaDe(dados) });
  redirect(r.status === 200 ? `${base}?ok=ensaio#programas` : comErro(base, r, "programas"));
}
