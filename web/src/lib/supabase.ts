import "server-only";
import { createServerClient } from "@supabase/ssr";
import { cookies } from "next/headers";

// Supabase só no servidor (server components, server actions, route handlers): o browser
// nunca fala com o Supabase diretamente, a CSP fica em connect-src 'self'.
// Ambiente: NEXT_PUBLIC_SUPABASE_URL e NEXT_PUBLIC_SUPABASE_ANON_KEY (chave pública).
// Sem elas (ainda não há projeto), as páginas de conta dizem "ainda não disponível".

export function supabaseConfigurado(): { url: string; chave: string } | null {
  const url = process.env.NEXT_PUBLIC_SUPABASE_URL;
  const chave = process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY;
  return url?.startsWith("https://") && chave ? { url, chave } : null;
}

/** Cliente com a sessão do piloto (cookies). Um por pedido. null sem configuração. */
export async function supabaseServidor() {
  const cfg = supabaseConfigurado();
  if (!cfg) return null;
  const jar = await cookies();
  return createServerClient(cfg.url, cfg.chave, {
    cookies: {
      getAll: () => jar.getAll(),
      setAll(lista) {
        // Num server component não se podem escrever cookies: o proxy renova a sessão.
        try {
          for (const { name, value, options } of lista) jar.set(name, value, options);
        } catch {
          /* lido só */
        }
      },
    },
  });
}
