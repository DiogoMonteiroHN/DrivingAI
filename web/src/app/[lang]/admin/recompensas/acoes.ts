"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { lerDefinicao } from "@/lib/recompensas";

const ERROS_BD = new Set(["incompleto", "participantes", "valores", "tipo"]);

function base(dados: FormData) {
  const l = String(dados.get("lang") ?? "");
  return `/${hasLocale(l) ? l : "pt"}/admin/recompensas`;
}

/** Guarda (e liga/desliga) uma recompensa. A base de dados volta a confirmar o Super Admin com
 *  2FA, os limites e que só liga com tudo escolhido; cada mudança fica na Auditoria. */
export async function definirRecompensa(dados: FormData): Promise<void> {
  const b = base(dados);
  const supabase = await exigirSuperAdmin();
  const v = lerDefinicao(dados);
  if (!v) redirect(`${b}?erro=valores`);
  const { data, error } = await supabase.rpc("recompensas_definir", v);
  if (error) redirect(`${b}?erro=${ERROS_BD.has(error.message) ? error.message : "geral"}`);
  redirect(`${b}?${data === true ? "ok=guardado" : "erro=geral"}`);
}

/** Corre já a atribuição (o mesmo que o pg_cron faz de hora a hora). */
export async function atribuirAgora(dados: FormData): Promise<void> {
  const b = base(dados);
  const supabase = await exigirSuperAdmin();
  const { data, error } = await supabase.rpc("recompensas_atribuir_agora");
  if (error || typeof data !== "number") redirect(`${b}?erro=geral`);
  redirect(`${b}?ok=atribuidas&n=${data}`);
}
