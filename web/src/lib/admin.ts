import "server-only";
import { notFound } from "next/navigation";
import { supabaseServidor } from "./supabase";

/** Só o Super Admin, com 2FA feito nesta sessão. Quem não é (ou ainda não entrou, ou não
 *  fez o 2FA) vê "não encontrado": o admin entra e faz o 2FA primeiro, noutra página.
 *  A proteção a sério é a da base de dados (RLS com is_super_admin, que exige aal2); isto
 *  é só uma camada a mais. */
export async function exigirSuperAdmin() {
  const supabase = await supabaseServidor();
  if (!supabase) notFound();
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) notFound();
  const { data: nivel } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  if (nivel?.currentLevel !== "aal2") notFound();
  const { data: admin } = await supabase.rpc("is_super_admin");
  if (admin !== true) notFound();
  return supabase;
}
