// Dois passos (2FA) nas páginas, rotas e ações do site: quem pode seguir e quem ainda tem de
// escrever o código. É a única resposta a esta pergunta em todo o site.
//
// Decide-se só com o que o servidor de Auth diz: `getUser(token)` confirma o token e devolve os
// fatores guardados lá; o nível (aal) lê-se desse mesmo token, já confirmado. Nunca se usa
// `mfa.getAuthenticatorAssuranceLevel()` sem token nem `session.user`: leem os fatores do cookie,
// que quem o tem pode mudar (sem fatores no cookie, o segundo passo deixava de ser pedido).
//
// Aqui não se importa nada do Next (nem "server-only"), para os testes correrem no Node.

import type { SupabaseClient, User } from "@supabase/supabase-js";
import { corpoJwt } from "./apagar-conta.ts";
import { type ClienteConfirmado, criarClienteDoToken } from "./supabase-cliente.ts";

/** Tem 2FA ligado e esta sessão não passou o segundo passo? `fatores` são os do servidor de Auth.
 *  Sem fatores (o Auth nem manda o campo), não falta nada: quem não usa 2FA nunca fica preso.
 *  Na dúvida (nível desconhecido, estado de fator que não conhecemos), falta. */
export function faltaSegundoPasso(
  fatores: readonly { status: string }[] | null | undefined,
  nivel: string | null | undefined,
): boolean {
  if (nivel === "aal2" || fatores === undefined || fatores === null) return false;
  return !Array.isArray(fatores) || fatores.some((f) => f?.status !== "unverified");
}

export type Sessao = {
  user: User;
  /** Para falar com a base de dados e o Storage por este piloto: só leva o token confirmado. */
  supabase: ClienteConfirmado;
  /** O token que o Auth confirmou (para chamar as funções do Supabase em nome do piloto). */
  token: string;
  /** "aal1" (só o primeiro passo), "aal2" (os dois), ou null se o token não o disser. */
  nivel: string | null;
  /** Falta o segundo passo: não abrir nada da conta. */
  falta: boolean;
};

/** A sessão deste pedido, confirmada no servidor de Auth (um pedido, o do `getUser`); null se não
 *  há ou não vale. Quem chama tem de olhar para `falta` e, daí em diante, usar só o `supabase` e o
 *  `token` que vêm daqui: o cliente dos cookies volta a lê-los em cada pedido e pode renovar a
 *  sessão pelo meio, e o que se confirmou foi só este token. */
export async function sessaoVerificada(supabase: { auth: Pick<SupabaseClient["auth"], "getSession" | "getUser"> }): Promise<Sessao | null> {
  const { data: s } = await supabase.auth.getSession();
  const token = s.session?.access_token;
  if (!token) return null;
  // Com o token à vista: o nível lido a seguir é o do token que o Auth acabou de confirmar.
  const { data: u } = await supabase.auth.getUser(token);
  const confirmado = u.user ? criarClienteDoToken(token) : null;
  if (!u.user || !confirmado) return null;
  const { aal } = corpoJwt(token);
  const nivel = typeof aal === "string" ? aal : null;
  return { user: u.user, supabase: confirmado, token, nivel, falta: faltaSegundoPasso(u.user.factors, nivel) };
}

/** O desafio deste fator não ficou registado: é só porque a conta ainda não acabou o registo? Antes da
 *  migração 20261220060000 a base de dados só registava os de quem já tem perfil, e exigi-lo aos outros
 *  era recusar-lhes sempre o código certo. Sem ela, `falta_segundo_passo` não existe e o perfil lê-se
 *  com o primeiro passo; com ela, um desafio por registar é mesmo um erro. O fator tem de ser desta
 *  conta: as tentativas contam-se nela. Tirar quando a migração estiver em produção. */
export async function semPerfilPorRegistar({ user, supabase }: Pick<Sessao, "user" | "supabase">, fator: string): Promise<boolean> {
  if (!user.factors?.some((f) => f.id === fator)) return false;
  const { error } = await supabase.rpc("falta_segundo_passo");
  if (error?.code !== "PGRST202") return false;
  const { data, error: porLer } = await supabase.from("profiles").select("id").eq("id", user.id).maybeSingle();
  return !porLer && !data;
}

/** Para onde vai quem não pode seguir: só o código, se já entrou; senão, entrar. */
export const ondeEntrar = (lang: string, sessao: Sessao | null, seguinte: string): string =>
  `/${lang}/entrar${sessao ? "/2fa" : ""}?seguinte=${encodeURIComponent(seguinte)}`;
