"use server";

import { hasLocale } from "@/i18n/config";
import { caminhoSeguinte } from "@/lib/seguinte";
import { supabaseServidor } from "@/lib/supabase";

export type EstadoEntrar = { estado: "novo" | "enviado" | "erroEmail" | "indisponivel" | "erro" };

const EMAIL = /^[^\s@]{1,64}@[^\s@]{1,190}\.[A-Za-z]{2,24}$/;

/** Pede um link para entrar. A resposta é a mesma quer a conta exista quer não (ninguém
 *  descobre que e-mails têm conta). Só contas já registadas: o registo é à parte. */
export async function pedirLink(_antes: EstadoEntrar, dados: FormData): Promise<EstadoEntrar> {
  const lang = String(dados.get("lang") ?? "");
  const email = String(dados.get("email") ?? "").trim().toLowerCase();
  if (!hasLocale(lang)) return { estado: "erro" };
  if (!EMAIL.test(email)) return { estado: "erroEmail" };
  const site = process.env.NEXT_PUBLIC_SITE_URL;
  const supabase = await supabaseServidor();
  if (!supabase || !site?.startsWith("https://")) return { estado: "indisponivel" };
  const seguinte = caminhoSeguinte(lang, String(dados.get("seguinte") ?? ""));
  // O e-mail do Supabase tem de levar para {{ .RedirectTo }}&token_hash={{ .TokenHash }}&type=email
  // (modelo a configurar no painel: ver docs/ESTADO.md).
  const volta = `${site}/${lang}/auth/confirmar?seguinte=${encodeURIComponent(seguinte)}`;
  const { error } = await supabase.auth.signInWithOtp({
    email,
    options: { shouldCreateUser: false, emailRedirectTo: volta },
  });
  // "Conta não existe" (4xx) dá a mesma resposta que o sucesso: nada se revela. Rede em
  // baixo, servidor em baixo ou limite do Auth (429): "algo correu mal".
  const status = error?.status ?? 0;
  if (error && !(status >= 400 && status < 500 && status !== 429)) return { estado: "erro" };
  return { estado: "enviado" };
}
