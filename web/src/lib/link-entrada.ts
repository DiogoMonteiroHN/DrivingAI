import "server-only";
import { headers } from "next/headers";
import { after } from "next/server";
import type { Locale } from "@/i18n/config";
import { chaveLimite, emailParaLimite, ipDoPedido, protecao, tokenCaptcha } from "@/lib/protecao-link";
import { caminhoSeguinte } from "@/lib/seguinte";
import { limiteLinkServidor, linkEnviadoServidor } from "@/lib/site-servidor";
import { criarCliente, supabaseConfigurado } from "@/lib/supabase-cliente";

export type EstadoLink = {
  estado: "novo" | "enviado" | "erroEmail" | "erroCaptcha" | "muitas" | "indisponivel" | "erro";
};

/** Recusas do Auth que só acontecem depois do CAPTCHA conferido. Contam como um envio: se "sem
 *  conta" não contasse, o limite revelava que e-mails têm conta. */
const CONTA_NA_MESMA = new Set(["otp_disabled", "signup_disabled", "user_not_found", "over_email_send_rate_limit"]);

const EMAIL = /^[^\s@]{1,64}@[^\s@]{1,190}\.[A-Za-z]{2,24}$/;

/** Sobe os contadores do IP e do par, e lê o do e-mail, na base de dados. true = dentro do limite; null = a base
 *  de dados não respondeu. */
async function dentroDoLimite(email: string, segredo: string): Promise<boolean | null> {
  const ip = ipDoPedido(await headers());
  const e = emailParaLimite(email);
  // O par e-mail+IP: quem pede o link de outra pessoa só gasta o seu próprio par.
  // Só pela função site-servidor (service role; o anon já não executa limite_link desde a
  // migração 20261220024300). null = função por configurar ou sem resposta.
  const r = await limiteLinkServidor({
    ip_hash: chaveLimite("ip", ip, segredo),
    par_hash: chaveLimite("par", `${e}|${ip}`, segredo),
    email_hash: chaveLimite("email", e, segredo),
  });
  if (!r) console.error("link: limites indisponíveis");
  return r ? r.valor : null;
}

/** Envia o link do e-mail (entrar ou criar conta). Responde logo "enviado", exista a conta
 *  ou não, e o pedido ao Supabase corre depois da resposta: nem a resposta nem o tempo que
 *  demora revelam que e-mails têm conta. Antes disso: CAPTCHA presente e limites por IP e por
 *  e-mail (iguais exista a conta ou não). `criar`: só no registo cria a conta se não existir. */
export async function enviarLink(lang: Locale, emailBruto: string, seguinte: string, criar: boolean,
  captchaBruto: unknown): Promise<EstadoLink> {
  const email = emailBruto.trim().toLowerCase();
  if (!EMAIL.test(email)) return { estado: "erroEmail" };
  let site: URL;
  try {
    site = new URL(process.env.SITE_URL ?? "");
  } catch {
    return { estado: "indisponivel" };
  }
  if (site.protocol !== "https:" || !supabaseConfigurado()) return { estado: "indisponivel" };
  const p = protecao();
  if (p.indisponivel) {
    console.error("link: falta TURNSTILE_SITE_KEY ou IP_HASH_SECRET em produção");
    return { estado: "indisponivel" };
  }
  const captchaToken = tokenCaptcha(captchaBruto);
  if (p.chaveSite && !captchaToken) return { estado: "erroCaptcha" };
  if (p.segredoLimites) {
    const ok = await dentroDoLimite(email, p.segredoLimites);
    // Em produção, sem limites não se envia (o segredo existe, por isso é uma falha real).
    if (ok === null && p.obrigatoria) return { estado: "indisponivel" };
    if (ok === false) return { estado: "muitas" };
  } else {
    console.warn("link: sem IP_HASH_SECRET, envio sem limites (só fora de produção)");
  }
  const volta = new URL(`/${lang}/auth/confirmar`, site);
  volta.searchParams.set("seguinte", caminhoSeguinte(lang, seguinte));
  after(async () => {
    // Sem cookies: o fluxo sem PKCE não guarda nada no browser neste passo.
    const supabase = criarCliente({ getAll: () => [], setAll: () => {} });
    const { error } = (await supabase?.auth.signInWithOtp({
      email,
      options: {
        shouldCreateUser: criar,
        emailRedirectTo: volta.toString(),
        // O Auth confere o token (com a chave secreta guardada no Supabase).
        ...(p.chaveSite && captchaToken ? { captchaToken } : {}),
      },
    })) ?? { error: null };
    // Só o estado (nunca o e-mail). Conta inexistente é 4xx (normal); 429 é o limite de
    // e-mails do Supabase (partilhado pelo site todo): fica registado para se ver.
    if (error && (error.status ?? 500) >= 500) console.error("link: o Auth falhou", error.status ?? "rede");
    if (error?.status === 429) console.warn("link: limite de e-mails do Auth");
    if (error?.code === "captcha_failed") console.warn("link: CAPTCHA recusado pelo Auth");
    // Só um pedido aceite (com o CAPTCHA conferido) gasta o limite do e-mail: assim ninguém o
    // esgota por outra pessoa com tokens inventados.
    if (supabase && (!error || CONTA_NA_MESMA.has(error.code ?? "")) && p.segredoLimites) {
      await linkEnviadoServidor(chaveLimite("email", emailParaLimite(email), p.segredoLimites));
    }
  });
  return { estado: "enviado" };
}
