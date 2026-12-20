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

/** Sem bloquear: esta sessão é de um Super Admin com 2FA feito? (Para mostrar o módulo no
 *  Hub; a proteção a sério continua a ser a RLS e o exigirSuperAdmin de cada página.) */
export async function eSuperAdmin(supabase: NonNullable<Awaited<ReturnType<typeof supabaseServidor>>>) {
  const { data: nivel } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  if (nivel?.currentLevel !== "aal2") return false;
  const { data: admin } = await supabase.rpc("is_super_admin");
  return admin === true;
}
