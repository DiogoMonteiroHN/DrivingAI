"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { caminhoSeguinte } from "@/lib/seguinte";
import { supabaseServidor } from "@/lib/supabase";

export type Estado2fa = { erro?: "codigo" | "sessao" | "erro" };

/** Verificação em dois passos (TOTP): sobe a sessão para aal2 (cookies novos) e segue. Os
 *  limites de tentativas são os do Auth do Supabase. */
export async function verificar2fa(_antes: Estado2fa, dados: FormData): Promise<Estado2fa> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) return { erro: "erro" };
  const codigo = String(dados.get("codigo") ?? "").replace(/\s/g, "");
  if (!/^\d{6}$/.test(codigo)) return { erro: "codigo" };
  const supabase = await supabaseServidor();
  if (!supabase) return { erro: "erro" };
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return { erro: "sessao" };
  const { data: f, error: e1 } = await supabase.auth.mfa.listFactors();
  const fator = f?.totp?.[0];
  if (e1 || !fator) return { erro: "erro" };
  const { error } = await supabase.auth.mfa.challengeAndVerify({ factorId: fator.id, code: codigo });
  if (error) return { erro: error.status && error.status < 500 ? "codigo" : "erro" };
  redirect(caminhoSeguinte(lang, String(dados.get("seguinte") ?? "")));
}
