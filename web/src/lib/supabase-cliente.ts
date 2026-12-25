import { createServerClient } from "@supabase/ssr";
import { createClient, type SupabaseClient } from "@supabase/supabase-js";

// Um só construtor do cliente Supabase (páginas, ações, rotas e proxy), para os cookies
// saírem sempre com as mesmas regras. Só no servidor: o browser nunca fala com o Supabase.
// Ambiente (só do servidor, lido em execução): SUPABASE_URL e SUPABASE_ANON_KEY.

export type CookieNovo = { name: string; value: string; options: Record<string, unknown> };
export type Cookies = {
  getAll(): { name: string; value: string }[];
  setAll(lista: CookieNovo[], cabecalhos: Record<string, string>): void;
};

export function supabaseConfigurado(): { url: string; chave: string } | null {
  const url = process.env.SUPABASE_URL;
  const chave = process.env.SUPABASE_ANON_KEY;
  return url?.startsWith("https://") && chave ? { url, chave } : null;
}

/** Pedidos ao Supabase nunca prendem uma página mais de 5 s. */
const comPrazo: typeof fetch = (u, i) => fetch(u, { ...i, signal: AbortSignal.timeout(5_000) });

export function criarCliente(cookies: Cookies) {
  const cfg = supabaseConfigurado();
  if (!cfg) return null;
  return createServerClient(cfg.url, cfg.chave, {
    // Sem PKCE: o link do e-mail traz um token_hash e troca-se no servidor (sem cookies de
    // verificador). Cookies da sessão inacessíveis ao JavaScript e só por HTTPS.
    auth: { flowType: "implicit" },
    cookieOptions: { httpOnly: true, secure: true, sameSite: "lax", path: "/" },
    global: { fetch: comPrazo },
    cookies,
  });
}

/** Cliente preso a um token que o Auth já confirmou: fala sempre em nome dessa sessão. Não lê os
 *  cookies nem renova nada, por isso não muda de sessão a meio do pedido (usar `.auth` nele dá erro).
 *  As funções que agem pelo piloto pedem este tipo: o cliente dos cookies não lhes serve. */
export type ClienteConfirmado = SupabaseClient & { readonly tokenConfirmado: string };

export function criarClienteDoToken(token: string): ClienteConfirmado | null {
  const cfg = supabaseConfigurado();
  if (!cfg) return null;
  const cliente = createClient(cfg.url, cfg.chave, { accessToken: async () => token, global: { fetch: comPrazo } });
  return Object.assign(cliente, { tokenConfirmado: token });
}

/** Cliente de quem não entrou, para o que é público. */
export const criarClienteAnonimo = () => criarCliente({ getAll: () => [], setAll() {} });
