import "server-only";
import { headers } from "next/headers";
import { after } from "next/server";
import type { Locale } from "@/i18n/config";
import { chaveLimite, emailParaLimite, ipDoPedido, protecao, tokenCaptcha } from "@/lib/protecao-link";
import { caminhoSeguinte } from "@/lib/seguinte";
import { limiteLinkServidor } from "@/lib/site-servidor";
import { criarCliente, supabaseConfigurado } from "@/lib/supabase-cliente";

export type EstadoLink = {
  estado: "novo" | "enviado" | "erroEmail" | "erroCaptcha" | "muitas" | "indisponivel" | "erro";
};

const EMAIL = /^[^\s@]{1,64}@[^\s@]{1,190}\.[A-Za-z]{2,24}$/;

/** Sobe os contadores (IP e e-mail) na base de dados. true = dentro do limite; null = a base
 *  de dados não respondeu. */
async function dentroDoLimite(email: string, segredo: string): Promise<boolean | null> {
  const supabase = criarCliente({ getAll: () => [], setAll: () => {} });
  if (!supabase) return null;
  const ip = ipDoPedido(await headers());
  const e = emailParaLimite(email);
  // O par e-mail+IP: quem pede o link de outra pessoa só gasta o seu próprio par.
  const h = {
    ip_hash: chaveLimite("ip", ip, segredo),
    par_hash: chaveLimite("par", `${e}|${ip}`, segredo),
    email_hash: chaveLimite("email", e, segredo),
  };
  // Pela função site-servidor quando SITE_SERVIDOR_TOKEN existe; senão (ou se falhar), pelo
  // caminho antigo, com a chave anon (fecha-se na migração 20261220024300).
  const pelaFuncao = await limiteLinkServidor(h);
  if (pelaFuncao) return pelaFuncao.valor;
  const { data, error } = await supabase.rpc("limite_link", {
    p_ip_hash: h.ip_hash,
    p_par_hash: h.par_hash,
    p_email_hash: h.email_hash,
  });
  if (error || typeof data !== "boolean") {
    console.error("link: limites indisponíveis", error?.code ?? "resposta inválida");
    return null;
  }
  return data;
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
  });
  return { estado: "enviado" };
}
