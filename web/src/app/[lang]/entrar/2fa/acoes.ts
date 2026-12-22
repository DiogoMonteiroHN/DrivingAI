"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { verificarCodigo2fa } from "@/lib/dois-passos";
import { caminhoSeguinte } from "@/lib/seguinte";
import { supabaseServidor } from "@/lib/supabase";

export type Estado2fa = { erro?: "codigo" | "limite" | "semTotp" | "sessao" | "erro" };

/** Verificação em dois passos (TOTP): sobe a sessão para aal2 (cookies novos) e segue.
 *  Limite próprio de 10 tentativas por hora por piloto (tentar_2fa na base de dados): os
 *  limites do Auth contam pelo IP do servidor do site, não pelo de cada piloto.
 *  Um TOTP por conta: usa-se o primeiro verificado. */
export async function verificar2fa(_antes: Estado2fa, dados: FormData): Promise<Estado2fa> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) return { erro: "erro" };
  const codigo = String(dados.get("codigo") ?? "").replace(/\s/g, "");
  if (!/^\d{6}$/.test(codigo)) return { erro: "codigo" };
  const supabase = await supabaseServidor();
  if (!supabase) return { erro: "erro" };
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return { erro: "sessao" };
  const fator = u.user.factors?.find((f) => f.factor_type === "totp" && f.status === "verified");
  if (!fator) return { erro: "semTotp" };
  const r = await verificarCodigo2fa(supabase, u.user.id, fator.id, codigo);
  if (r !== "ok") return { erro: r };
  redirect(caminhoSeguinte(lang, String(dados.get("seguinte") ?? "")));
}
