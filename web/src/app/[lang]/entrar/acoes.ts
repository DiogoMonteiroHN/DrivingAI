"use server";

import { after } from "next/server";
import { hasLocale } from "@/i18n/config";
import { caminhoSeguinte } from "@/lib/seguinte";
import { criarCliente, supabaseConfigurado } from "@/lib/supabase-cliente";

export type EstadoEntrar = { estado: "novo" | "enviado" | "erroEmail" | "indisponivel" | "erro" };

const EMAIL = /^[^\s@]{1,64}@[^\s@]{1,190}\.[A-Za-z]{2,24}$/;

/** Pede um link para entrar. Responde logo "enviado", exista a conta ou não, e o pedido ao
 *  Supabase corre depois da resposta: nem a resposta nem o tempo que demora revelam que
 *  e-mails têm conta. Só contas já registadas (o registo é à parte). */
export async function pedirLink(_antes: EstadoEntrar, dados: FormData): Promise<EstadoEntrar> {
  const lang = String(dados.get("lang") ?? "");
  const email = String(dados.get("email") ?? "").trim().toLowerCase();
  if (!hasLocale(lang)) return { estado: "erro" };
  if (!EMAIL.test(email)) return { estado: "erroEmail" };
  let site: URL;
  try {
    site = new URL(process.env.SITE_URL ?? "");
  } catch {
    return { estado: "indisponivel" };
  }
  if (site.protocol !== "https:" || !supabaseConfigurado()) return { estado: "indisponivel" };
  const volta = new URL(`/${lang}/auth/confirmar`, site);
  volta.searchParams.set("seguinte", caminhoSeguinte(lang, String(dados.get("seguinte") ?? "")));
  after(async () => {
    // Sem cookies: o fluxo sem PKCE não guarda nada no browser neste passo.
    const supabase = criarCliente({ getAll: () => [], setAll: () => {} });
    const { error } = (await supabase?.auth.signInWithOtp({
      email,
      options: { shouldCreateUser: false, emailRedirectTo: volta.toString() },
    })) ?? { error: null };
    // Só o estado (nunca o e-mail) e só os erros do servidor (conta inexistente é 4xx).
    if (error && (error.status ?? 500) >= 500) console.error("entrar: o Auth falhou", error.status ?? "rede");
  });
  return { estado: "enviado" };
}
