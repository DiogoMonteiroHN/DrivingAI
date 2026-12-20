"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { lerPreco } from "@/lib/custos";

/** Preços para estimar o custo por piloto. Vazio = por definir. A base de dados volta a
 *  confirmar o Super Admin com 2FA e os limites. */
export async function definirPrecos(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const base = `/${hasLocale(lang) ? lang : "pt"}/admin/custos`;
  const supabase = await exigirSuperAdmin();
  const gb = lerPreco(dados.get("gb"));
  const mil = lerPreco(dados.get("mil"));
  if (gb === undefined || mil === undefined) redirect(`${base}?erro=precos`);
  const { error } = await supabase.rpc("definir_precos_custos", { p_gb_mes: gb, p_mil_caracteres: mil });
  redirect(`${base}?${error ? "erro" : "ok"}=precos`);
}
