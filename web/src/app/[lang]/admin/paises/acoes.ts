"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { alvoPais, codigoPais, erroAdmin, estadoPais, notasPais } from "@/lib/admin-paises-utilizadores";

// Super Admin → Países (PLANO §4.21): mudar o estado de um país ou de uma zona e as notas
// fiscais. A base de dados volta a confirmar o Super Admin com 2FA, a regra da UE inteira,
// o limite de pedidos e regista cada mudança (country_changes / admin_auditoria).

function voltar(lang: string, q: string): never {
  redirect(`/${hasLocale(lang) ? lang : "pt"}/admin/paises?${q}`);
}

export async function mudarEstado(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  const alvo = alvoPais(dados.get("alvo"));
  const novo = estadoPais(dados.get("estado"));
  if (!alvo || !novo) voltar(lang, "erro=invalido");
  // Abrir pede a lista de verificação confirmada (PLANO: "antes de abrir…").
  if (novo === "aberto" && dados.get("confirmo") !== "1") voltar(lang, "erro=confirmar");
  const { error } = await supabase.rpc("mudar_estado_pais", { alvo, novo });
  if (error) {
    voltar(lang, `erro=${error.code === "23514" && /União Europeia/.test(error.message) ? "ue" : erroAdmin(error.code)}`);
  }
  voltar(lang, "ok=estado");
}

export async function guardarNotas(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  const code = codigoPais(dados.get("code"));
  const notas = notasPais(dados.get("notas"));
  if (!code || notas === null) voltar(lang, "erro=invalido");
  const { error } = await supabase.rpc("admin_definir_notas_pais", { p_code: code, p_notas: notas });
  voltar(lang, error ? `erro=${erroAdmin(error.code)}` : "ok=notas");
}
