"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirConta, sessaoCompleta } from "@/lib/conta";
import { chamarPagamentos, chamarReferencia, erroPagamento } from "@/lib/pagamentos";

/** Abre o pagamento no Stripe (Pro ou Equipa, mensal ou anual). O plano só muda pelo webhook. */
export async function abrirPagamento(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const aqui = `/${lang}/conta/plano`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=falhou`);
  const periodo = dados.get("periodo") === "anual" ? "anual" : "mensal";
  const plano = dados.get("plano") === "equipa" ? "equipa" : "pro";
  const r = await chamarPagamentos(conta.supabase, { acao: "checkout", plano, periodo, lang });
  const url = typeof r.corpo?.url === "string" ? r.corpo.url : null;
  if (r.status === 200 && url && /^https:\/\/checkout\.stripe\.com\//.test(url)) redirect(url);
  redirect(`${aqui}?erro=${erroPagamento(r)}`);
}

/** Abre o portal do Stripe (mudar cartão, ver faturas, cancelar). */
export async function abrirPortal(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const aqui = `/${lang}/conta/plano`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=falhouPortal`);
  const r = await chamarPagamentos(conta.supabase, { acao: "portal", lang });
  const url = typeof r.corpo?.url === "string" ? r.corpo.url : null;
  if (r.status === 200 && url && /^https:\/\/billing\.stripe\.com\//.test(url)) redirect(url);
  const e = erroPagamento(r);
  redirect(`${aqui}?erro=${e === "falhou" ? "falhouPortal" : e}`);
}

/** Pede uma referência Multibanco ou um pagamento MB WAY. O valor é sempre o do servidor. */
export async function criarReferencia(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const aqui = `/${lang}/conta/plano`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=falhou`);
  const r = await chamarReferencia(conta.supabase, {
    acao: "criar",
    plano: dados.get("plano") === "equipa" ? "equipa" : "pro",
    periodo: dados.get("periodo") === "anual" ? "anual" : "mensal",
    metodo: dados.get("metodo") === "mbway" ? "mbway" : "multibanco",
    telemovel: String(dados.get("telemovel") ?? "").slice(0, 30),
  });
  redirect(r.status === 200 ? `${aqui}?referencia=${r.corpo?.incerto === true ? "incerto" : "criado"}` : `${aqui}?erro=${erroPagamento(r)}`);
}

/** "Já paguei": o servidor pergunta ao fornecedor se está pago. */
export async function verificarReferencia(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const aqui = `/${lang}/conta/plano`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=falhou`);
  const r = await chamarReferencia(conta.supabase, { acao: "verificar", id: String(dados.get("id") ?? "") });
  if (r.status !== 200) redirect(`${aqui}?erro=${erroPagamento(r)}`);
  const e = r.corpo?.estado;
  redirect(`${aqui}?referencia=${e === "pago" ? "pago" : e === "pago_sem_efeito" ? "sem_efeito" : e === "expirado" || e === "recusado" || e === "incerto" ? e : "pendente"}&ref=${encodeURIComponent(String(dados.get("id") ?? ""))}`);
}

/** NIF e nome para a fatura dos pagamentos por Multibanco/MB WAY (a base de dados valida). */
export async function guardarFatura(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const aqui = `/${lang}/conta/plano`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?fatura=falhou`);
  const { data, error } = await conta.supabase.rpc("guardar_dados_fatura", {
    p_nif: String(dados.get("nif") ?? "").slice(0, 40), p_nome: String(dados.get("nome") ?? "").slice(0, 200),
  });
  redirect(`${aqui}?fatura=${!error && ["ok", "apagado", "nif", "nome"].includes(data) ? data : "falhou"}`);
}

/** Livre resolução (14 dias): regista o pedido, já confirmado pelo piloto na página própria. */
export async function resolverContrato(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const id = String(dados.get("id") ?? "");
  const aqui = `/${lang}/conta/plano`;
  const pagina = `${aqui}/livre-resolucao?id=${encodeURIComponent(id)}`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${pagina}&erro=falhou`);
  // sub_…: subscrição com cartão; lug_…: lugares extra do Equipa; LM…: Multibanco ou MB WAY.
  const funcao = id.startsWith("sub_") ? "pedir_livre_resolucao_cartao" : id.startsWith("lug_") ? "pedir_livre_resolucao_lugares" : "pedir_livre_resolucao";
  const { data, error } = await conta.supabase.rpc(funcao, { p_id: id.slice(0, 260), p_email: String(dados.get("email") ?? "").slice(0, 254) });
  // "repetido": o primeiro pedido já conta.
  if (!error && (data === "ok" || data === "repetido")) redirect(`${aqui}?resolver=ok`);
  // Prazo acabado: a própria página já o diz.
  if (!error && data === "prazo") redirect(pagina);
  redirect(`${pagina}&erro=${!error && data === "email" ? "email" : "falhou"}`);
}

/** O mesmo, pedido pela própria página enquanto espera: sem mudar de endereço nem de mensagem.
 *  A função confirma a sessão e só pergunta pelos pedidos do próprio piloto. */
export async function perguntarPeloPagamento(id: string): Promise<void> {
  if (typeof id !== "string" || !/^LM[0-9A-F]{12}$/.test(id)) return;
  const s = await sessaoCompleta();
  if (!s) return;
  await chamarReferencia(s.supabase, { acao: "verificar", id });
}
