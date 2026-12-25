"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";

/** Liga ou desliga os dados dos outros carros. Para ligar é preciso confirmar que a política de
 *  privacidade publicada já fala deles. A base de dados volta a conferir o Super Admin com 2FA e
 *  regista a mudança na auditoria. */
export async function mudarConcorrentes(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const base = `/${hasLocale(lang) ? lang : "pt"}/admin/extras`;
  const supabase = await exigirSuperAdmin();
  const ligar = dados.get("ligar");
  if (ligar !== "0" && ligar !== "1") redirect(`${base}?erro=mudar`);
  if (ligar === "1" && dados.get("confirmo") !== "1") redirect(`${base}?erro=falta`);
  const { error } = await supabase.rpc("definir_extras_concorrentes", { p_ligado: ligar === "1" });
  redirect(`${base}?${error ? "erro" : "ok"}=mudar`);
}
