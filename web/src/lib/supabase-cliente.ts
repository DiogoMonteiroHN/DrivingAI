import { createServerClient } from "@supabase/ssr";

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
