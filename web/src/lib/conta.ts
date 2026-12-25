import "server-only";
import { redirect } from "next/navigation";
import type { Locale } from "@/i18n/config";
import { VERSAO_LEGAL } from "@/legal/tipos";
import { ondeEntrar, type Sessao, sessaoVerificada } from "./segundo-passo";
import { supabaseConfigurado, supabaseServidor } from "./supabase";

/** A sessão deste pedido, confirmada no Auth (null se não há). Quem chama tem de olhar para `falta`. */
export async function sessaoDoPedido(): Promise<Sessao | null> {
  const cookies = await supabaseServidor();
  return cookies && sessaoVerificada(cookies);
}

/** Sessão iniciada e, a quem tem 2FA, o segundo passo feito nela; senão, manda fazer o que falta e
 *  volta a `aqui`. Sem Supabase configurado: null. */
export async function exigirSessao(lang: Locale, aqui: string) {
  if (!supabaseConfigurado()) return null;
  const s = await sessaoDoPedido();
  if (!s || s.falta) redirect(ondeEntrar(lang, s, aqui));
  return s;
}

/** O mesmo sem mandar ninguém para lado nenhum: null se falta entrar ou o segundo passo. */
export async function sessaoCompleta() {
  const s = await sessaoDoPedido();
  return s && !s.falta ? s : null;
}

/** Área "conta": sessão (com o 2FA de quem o tem), registo acabado e os Termos de agora aceites. */
export async function exigirConta(lang: Locale, aqui: string) {
  const sessao = await exigirSessao(lang, aqui);
  if (!sessao) return null;
  const { supabase, user } = sessao;
  // Conta criada mas registo por acabar (sem perfil): acabar primeiro.
  const { data: perfil, error } = await supabase
    .from("profiles")
    .select("id, termos_versao")
    .eq("id", user.id)
    .maybeSingle();
  if (!error && !perfil) redirect(`/${lang}/registo?seguinte=${encodeURIComponent(aqui)}`);
  // Sem a versão atual dos Termos e da Política de Privacidade aceite (contas de antes do 4.6,
  // ou uma versão nova): aceitar primeiro. Se a leitura falhar, o painel abre na mesma (nunca
  // fica preso aqui).
  if (!error && perfil && (perfil as { termos_versao?: string | null }).termos_versao !== VERSAO_LEGAL) {
    redirect(`/${lang}/aceitar-termos?seguinte=${encodeURIComponent(aqui)}`);
  }
  return sessao;
}
