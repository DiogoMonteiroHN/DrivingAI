"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { chamarPagamentos, chamarReferencia } from "@/lib/pagamentos";
import { centimos, FORNECEDORES, METODOS, mudancaGrande, valorDeReferencia } from "@/lib/precos";

const voltar = (lang: string, q = "") => redirect(`/${lang}/admin/precos${q}`);
const lingua = (d: FormData) => {
  const l = String(d.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
};

/** Novo preço de um plano (ou do lugar extra do Equipa) e período: a função `pagamentos` cria-o no Stripe e grava-o. */
export async function novoPreco(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const supabase = await exigirSuperAdmin();
  const plano = String(dados.get("plano") ?? "");
  const periodo = String(dados.get("periodo") ?? "");
  const valor = centimos(String(dados.get("valor") ?? ""));
  if (!["pro", "equipa", "lugar"].includes(plano) || !["mensal", "anual"].includes(periodo) || valor === null) return voltar(lang, "?erro=valor");
  if (dados.get("confirmo") !== "sim") voltar(lang, "?erro=confirmar");
  // Um valor muito diferente do atual pede uma segunda confirmação (com o valor à vista).
  const { data, error } = await supabase.rpc("admin_precos");
  if (error) voltar(lang, "?erro=falhou");
  const linhas = (data ?? []) as { plano: string; periodo: string; ativo: boolean; valor_cents: number }[];
  const chave = `${plano}_${periodo}`;
  if (mudancaGrande(valorDeReferencia(chave, linhas), valor) && dados.get("grande") !== String(valor)) {
    voltar(lang, `?erro=grande&chave=${chave}&valor=${valor}#${chave}`);
  }
  const r = await chamarPagamentos(supabase, { acao: "admin_preco", plano, periodo, valor });
  if (r.status === 200) voltar(lang, r.corpo?.mudou === false ? "?ok=igual" : "?ok=preco");
  const erro = typeof r.corpo?.erro === "string" ? r.corpo.erro : null;
  const CODIGOS: Record<string, string> = {
    em_preparacao: "stripe", admin: "admin", muitas: "muitas", stripe: "recusou", preco_segredo: "segredo",
  };
  // Sem resposta (tempo esgotado) ou falha a meio: não se sabe se gravou.
  voltar(lang, `?erro=${(erro && CODIGOS[erro]) ?? "incerto"}`);
}

/** Métodos de pagamento de um país (a base de dados volta a validar tudo). */
export async function metodosPais(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const supabase = await exigirSuperAdmin();
  const pais = String(dados.get("pais") ?? "");
  // O cartão é sempre aceite (a base de dados também o garante).
  const metodos = METODOS.filter((m) => m === "cartao" || dados.get(`m_${m}`) === "sim");
  const forn = (k: string) => {
    const v = String(dados.get(k) ?? "");
    return (FORNECEDORES as readonly string[]).includes(v) ? v : null;
  };
  if (!/^[A-Z]{2}$/.test(pais)) voltar(lang, "?erro=falhou#metodos");
  const fMb = metodos.includes("multibanco") ? forn("f_multibanco") : null;
  const fMbway = metodos.includes("mbway") ? forn("f_mbway") : null;
  if ((metodos.includes("multibanco") && !fMb) || (metodos.includes("mbway") && !fMbway)) voltar(lang, "?erro=fornecedor#metodos");
  const { error } = await supabase.rpc("definir_metodos_pais", {
    p_pais: pais, p_metodos: metodos, p_fornecedor_multibanco: fMb, p_fornecedor_mbway: fMbway,
  });
  voltar(lang, error ? "?erro=falhou#metodos" : "?ok=metodos#metodos");
}

const fornecedorDe = (d: FormData) => {
  const v = String(d.get("fornecedor") ?? "");
  return (FORNECEDORES as readonly string[]).includes(v) ? v : null;
};

/** Guarda uma chave do ifthenpay ou do Eupago no Vault. Nunca volta ao browser nem ao endereço. */
export async function chaveFornecedor(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const supabase = await exigirSuperAdmin();
  const fornecedor = fornecedorDe(dados);
  const chave = String(dados.get("chave") ?? "").trim();
  if (!fornecedor || !/^[A-Za-z0-9-]{6,60}$/.test(chave)) return voltar(lang, "?erro=chave#fornecedores");
  const { error } = await supabase.rpc("definir_chave_pagamento", {
    p_fornecedor: fornecedor, p_campo: String(dados.get("campo") ?? ""), p_modo: String(dados.get("modo") ?? ""), p_chave: chave,
    p_forcar: dados.get("forcar") === "sim",
  });
  if (error?.message?.includes("pedidos abertos")) {
    const id = `${fornecedor}-${dados.get("campo")}${fornecedor === "eupago" ? `_${dados.get("modo")}` : ""}`;
    return voltar(lang, `?erro=abertos&trocar=${encodeURIComponent(id)}#fornecedores`);
  }
  voltar(lang, error ? "?erro=chave#fornecedores" : "?ok=chave#fornecedores");
}

export async function ligarFornecedor(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const supabase = await exigirSuperAdmin();
  const fornecedor = fornecedorDe(dados);
  const modo = dados.get("modo") === "real" ? "real" : "teste";
  const ligado = dados.get("ligado") === "sim";
  const periodos = ["mensal", "anual"].filter((p) => dados.get(`p_${p}`) === "sim");
  if (!fornecedor || periodos.length === 0) return voltar(lang, "?erro=periodos#fornecedores");
  if (ligado && modo === "real" && dados.get("confirmo") !== "sim") return voltar(lang, "?erro=real#fornecedores");
  // Prepara a ronda (pergunta pelos pagamentos cujo aviso se perdeu); em modo real é obrigatória.
  if (ligado) {
    const r = await chamarReferencia(supabase, { acao: "admin_ronda" });
    if (r.status !== 200) return voltar(lang, "?erro=ronda#fornecedores");
  }
  const { error } = await supabase.rpc("definir_fornecedor_pagamento", {
    p_fornecedor: fornecedor, p_modo: modo, p_ligado: ligado, p_periodos: periodos,
  });
  const erro = error?.message?.includes("faltam chaves") ? "faltam" : error?.message?.includes("falta aviso") ? "aviso" : error?.message?.includes("falta ronda") ? "semRonda" : "falhou";
  voltar(lang, error ? `?erro=${erro}#fornecedores` : "?ok=fornecedor#fornecedores");
}

/** Pede ao ifthenpay para nos avisar dos pagamentos (as chaves ficam no servidor). */
export async function ativarAviso(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const supabase = await exigirSuperAdmin();
  const r = await chamarReferencia(supabase, { acao: "admin_aviso" });
  voltar(lang, r.status === 200 ? "?ok=aviso#fornecedores" : r.corpo?.erro === "chaves" ? "?erro=faltam#fornecedores" : "?erro=avisoFalhou#fornecedores");
}

/** Verificar um pagamento no fornecedor, ou simulá-lo (só em modo de teste). */
export async function referenciaAdmin(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const supabase = await exigirSuperAdmin();
  const acao = dados.get("acao") === "admin_simular" ? "admin_simular" : "admin_verificar";
  const r = await chamarReferencia(supabase, { acao, id: String(dados.get("id") ?? "") });
  const estado = typeof r.corpo?.estado === "string" ? r.corpo.estado : "";
  if (r.status !== 200) return voltar(lang, `?erro=${r.corpo?.erro === "espera" ? "espera" : "refFalhou"}#referencias`);
  voltar(lang, estado === "pago" ? "?ok=refPago#referencias" : estado === "pago_sem_efeito" ? "?erro=semEfeito#referencias"
    : estado === "espera" ? "?erro=espera#referencias" : estado === "erro_consulta" ? "?erro=refFalhou#referencias" : "?ok=refPorPagar#referencias");
}

/** Acaba já o plano dado por um pagamento por referência (reembolso, engano ou teste). */
export async function terminarPlano(dados: FormData): Promise<void> {
  const lang = lingua(dados);
  const supabase = await exigirSuperAdmin();
  const id = String(dados.get("id") ?? "");
  if (dados.get("confirmo") !== "sim" || !/^LM[0-9A-F]{12}$/.test(id)) return voltar(lang, "?erro=falhou#referencias");
  const { data, error } = await supabase.rpc("terminar_plano_referencia", { p_id: id });
  voltar(lang, error ? "?erro=falhou#referencias" : data === "ok" ? "?ok=terminado#referencias" : "?erro=naoVigor#referencias");
}
