import "server-only";
import { notFound } from "next/navigation";
import { sessaoDoPedido } from "./conta";
import type { ClienteConfirmado } from "./supabase-cliente";

/** Só o Super Admin, com 2FA feito nesta sessão. Quem não é (ou ainda não entrou, ou não
 *  fez o 2FA) vê "não encontrado": o admin entra e faz o 2FA primeiro, noutra página.
 *  A proteção a sério é a da base de dados (RLS com is_super_admin, que exige aal2); isto
 *  é só uma camada a mais. */
export async function exigirSuperAdmin() {
  const s = await sessaoDoPedido();
  if (!s || !(await eSuperAdmin(s.supabase, s.nivel))) notFound();
  return s.supabase;
}

/** Sem bloquear: esta sessão é de um Super Admin com 2FA feito? (Para mostrar o módulo no
 *  Hub; a proteção a sério continua a ser a RLS e o exigirSuperAdmin de cada página.) `nivel` é
 *  o de `sessaoDoPedido` (ou de `exigirConta`), para não voltar a perguntar ao Auth. */
export async function eSuperAdmin(supabase: ClienteConfirmado, nivel: string | null) {
  if (nivel !== "aal2") return false;
  const { data: admin } = await supabase.rpc("is_super_admin");
  return admin === true;
}
