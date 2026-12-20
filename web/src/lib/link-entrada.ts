import "server-only";
import { after } from "next/server";
import type { Locale } from "@/i18n/config";
import { caminhoSeguinte } from "@/lib/seguinte";
import { criarCliente, supabaseConfigurado } from "@/lib/supabase-cliente";

export type EstadoLink = { estado: "novo" | "enviado" | "erroEmail" | "indisponivel" | "erro" };

const EMAIL = /^[^\s@]{1,64}@[^\s@]{1,190}\.[A-Za-z]{2,24}$/;

/** Envia o link do e-mail (entrar ou criar conta). Responde logo "enviado", exista a conta
 *  ou não, e o pedido ao Supabase corre depois da resposta: nem a resposta nem o tempo que
 *  demora revelam que e-mails têm conta. `criar`: só no registo cria a conta se não existir. */
export function enviarLink(lang: Locale, emailBruto: string, seguinte: string, criar: boolean): EstadoLink {
  const email = emailBruto.trim().toLowerCase();
  if (!EMAIL.test(email)) return { estado: "erroEmail" };
  let site: URL;
  try {
    site = new URL(process.env.SITE_URL ?? "");
  } catch {
    return { estado: "indisponivel" };
  }
  if (site.protocol !== "https:" || !supabaseConfigurado()) return { estado: "indisponivel" };
  const volta = new URL(`/${lang}/auth/confirmar`, site);
  volta.searchParams.set("seguinte", caminhoSeguinte(lang, seguinte));
  after(async () => {
    // Sem cookies: o fluxo sem PKCE não guarda nada no browser neste passo.
    const supabase = criarCliente({ getAll: () => [], setAll: () => {} });
    const { error } = (await supabase?.auth.signInWithOtp({
      email,
      options: { shouldCreateUser: criar, emailRedirectTo: volta.toString() },
    })) ?? { error: null };
    // Só o estado (nunca o e-mail). Conta inexistente é 4xx (normal); 429 é o limite de
    // e-mails do Supabase (partilhado pelo site todo): fica registado para se ver.
    if (error && (error.status ?? 500) >= 500) console.error("link: o Auth falhou", error.status ?? "rede");
    if (error?.status === 429) console.warn("link: limite de e-mails do Auth");
  });
  return { estado: "enviado" };
}
