"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";
import {
  erroEquipa, impostosDoFormulario, lugaresDoFormulario, moedaDoFormulario, resultadoLugares, valorDoFormulario,
} from "@/lib/equipa-gestao";
import { chamarPagamentos } from "@/lib/pagamentos";

const UUID = /^[0-9a-f-]{36}$/;

async function contexto(dados: FormData) {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const aqui = `/${lang}/conta/minha-equipa`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=falhou`);
  return { conta, aqui };
}

/** Cria a equipa (só com o plano Equipa; a base de dados verifica). */
export async function criarEquipa(dados: FormData): Promise<void> {
  const { conta, aqui } = await contexto(dados);
  const { error } = await conta.supabase.rpc("criar_equipa", { p_nome: String(dados.get("nome") ?? "").slice(0, 120) });
  redirect(error ? `${aqui}?erro=${erroEquipa(error)}` : `${aqui}?ok=criada`);
}

export async function criarConvite(dados: FormData): Promise<void> {
  const { conta, aqui } = await contexto(dados);
  const { error } = await conta.supabase.rpc("criar_convite_equipa");
  redirect(error ? `${aqui}?erro=${erroEquipa(error)}#convites` : `${aqui}?ok=convite#convites`);
}

export async function cancelarConvite(dados: FormData): Promise<void> {
  const { conta, aqui } = await contexto(dados);
  const codigo = String(dados.get("codigo") ?? "");
  if (!/^[0-9a-f]{12}$/.test(codigo)) redirect(`${aqui}?erro=falhou`);
  const { data, error } = await conta.supabase.rpc("cancelar_convite_equipa", { p_codigo: codigo });
  redirect(error || data === false ? `${aqui}?erro=falhou#convites` : `${aqui}#convites`);
}

export async function removerMembro(dados: FormData): Promise<void> {
  const { conta, aqui } = await contexto(dados);
  const nome = String(dados.get("nome") ?? "");
  if (!/^[A-Za-z0-9_.-]{3,24}$/.test(nome)) redirect(`${aqui}?erro=falhou`);
  const { data, error } = await conta.supabase.rpc("remover_membro_equipa", { p_nome: nome });
  redirect(error || data === false ? `${aqui}?erro=falhou#membros` : `${aqui}?ok=removido#membros`);
}

export async function apagarEquipa(dados: FormData): Promise<void> {
  const { conta, aqui } = await contexto(dados);
  if (dados.get("confirmo") !== "1") redirect(`${aqui}?erro=confirmar#apagar`);
  const { data, error } = await conta.supabase.rpc("apagar_minha_equipa");
  redirect(error || data === false ? `${aqui}?erro=falhou` : `${aqui}?ok=apagada`);
}

export async function sairEquipa(dados: FormData): Promise<void> {
  const { conta, aqui } = await contexto(dados);
  const equipa = String(dados.get("equipa") ?? "");
  if (!UUID.test(equipa)) redirect(`${aqui}?erro=falhou`);
  const { data, error } = await conta.supabase.rpc("sair_equipa", { p_team: equipa });
  redirect(error || data === false ? `${aqui}?erro=falhou` : `${aqui}?ok=saiu`);
}

/** Aceita um convite (página /<língua>/equipa/<código>). */
export async function entrarEquipa(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const codigo = String(dados.get("codigo") ?? "");
  const volta = `/${lang}/equipa/${/^[0-9a-f]{12}$/.test(codigo) ? codigo : ""}`;
  const conta = await exigirConta(lang, volta);
  if (!conta || !/^[0-9a-f]{12}$/.test(codigo)) redirect(`${volta}?erro=convite`);
  const { error } = await conta.supabase.rpc("entrar_equipa", { p_codigo: codigo });
  const e = error ? erroEquipa(error) : null;
  // Quem entra não é o dono: a mensagem do plano é outra.
  if (e) redirect(`${volta}?erro=${e === "plano" ? "planoDono" : e}`);
  // Já paga o Pro e ficou com um lugar pago: vai para O meu plano, que mostra o aviso (nunca
  // se cancela nem reembolsa sozinho; decide o piloto).
  const [sub, lugar] = await Promise.all([
    conta.supabase.from("subscriptions").select("plano, estado").eq("user_id", conta.user.id).maybeSingle(),
    conta.supabase.rpc("meu_lugar_pago_equipa"),
  ]);
  const duplo = sub.data?.plano === "pro" && ["ativa", "teste", "pagamento_falhou"].includes(String(sub.data?.estado))
    && Array.isArray(lugar.data) && lugar.data.length === 1;
  redirect(duplo ? `/${lang}/conta/plano` : `/${lang}/conta/equipa`);
}

/** Muda o número de lugares do Equipa (4.4). Só pede ao Stripe (função `pagamentos`); os lugares
 *  mudam quando o webhook ler a subscrição. Para aumentar vai o preço por lugar que o dono viu. */
export async function mudarLugares(dados: FormData): Promise<void> {
  const { conta, aqui } = await contexto(dados);
  if (dados.get("confirmo") !== "1") redirect(`${aqui}?erro=lugaresConfirmar#lugares`);
  const lugares = lugaresDoFormulario(dados.get("lugares"));
  if (lugares === null) redirect(`${aqui}?erro=falhou#lugares`);
  // O preço que o dono viu: a função só cobra se o do Stripe for este (valor, moeda e IVA).
  const visto = {
    valor: valorDoFormulario(dados.get("valor")),
    moeda: moedaDoFormulario(dados.get("moeda")),
    impostos: impostosDoFormulario(dados.get("impostos")),
  };
  const r = await chamarPagamentos(conta.supabase, { acao: "lugares", lugares, ...visto });
  const x = resultadoLugares(r);
  redirect("ok" in x ? `${aqui}?ok=${x.ok}#lugares` : `${aqui}?erro=${x.erro}#lugares`);
}
