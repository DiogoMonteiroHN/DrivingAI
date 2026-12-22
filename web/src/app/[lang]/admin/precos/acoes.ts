"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { chamarPagamentos } from "@/lib/pagamentos";
import { centimos, METODOS, FORNECEDORES } from "@/lib/precos";

const voltar = (lang: string, q = "") => redirect(`/${lang}/admin/precos${q}`);
const lingua = (d: FormData) => {
  const l = String(d.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
};

/** Novo preço de um plano e período: a função `pagamentos` cria-o no Stripe e grava-o. */
export async function novoPreco(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  await exigirSuperAdmin();
  const plano = String(dados.get("plano") ?? "");
  const periodo = String(dados.get("periodo") ?? "");
  const valor = centimos(String(dados.get("valor") ?? ""));
  if (!["pro", "equipa"].includes(plano) || !["mensal", "anual"].includes(periodo) || valor === null) voltar(lang, "?erro=valor");
  if (dados.get("confirmo") !== "sim") voltar(lang, "?erro=confirmar");
  const r = await chamarPagamentos({ acao: "admin_preco", plano, periodo, valor });
  const erro = typeof r.corpo?.erro === "string" ? r.corpo.erro : null;
  if (r.status === 200) voltar(lang, r.corpo?.mudou === false ? "?ok=igual" : "?ok=preco");
  voltar(lang, `?erro=${erro === "em_preparacao" ? "stripe" : erro === "admin" ? "admin" : erro === "muitas" ? "muitas" : "falhou"}`);
}

/** Métodos de pagamento de um país (a base de dados volta a validar tudo). */
export async function metodosPais(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const supabase = await exigirSuperAdmin();
  const pais = String(dados.get("pais") ?? "");
  const metodos = METODOS.filter((m) => dados.get(`m_${m}`) === "sim");
  const forn = (k: string) => {
    const v = String(dados.get(k) ?? "");
    return (FORNECEDORES as readonly string[]).includes(v) ? v : null;
  };
  if (!/^[A-Z]{2}$/.test(pais) || metodos.length === 0) voltar(lang, "?erro=metodos#metodos");
  const fMb = metodos.includes("multibanco") ? forn("f_multibanco") : null;
  const fMbway = metodos.includes("mbway") ? forn("f_mbway") : null;
  if ((metodos.includes("multibanco") && !fMb) || (metodos.includes("mbway") && !fMbway)) voltar(lang, "?erro=fornecedor#metodos");
  const { error } = await supabase.rpc("definir_metodos_pais", {
    p_pais: pais, p_metodos: metodos, p_fornecedor_multibanco: fMb, p_fornecedor_mbway: fMbway,
  });
  voltar(lang, error ? "?erro=falhou#metodos" : "?ok=metodos#metodos");
}
