// Pedidos ao Supabase que só o servidor do site faz (chave do debrief e limites do link de
// entrada) pela função site-servidor, em vez de chamar as funções da base de dados com a
// chave anon (auditoria de 21/12, docs/auditoria/2026-12-21-producao.md).
//
// Só se usa quando SITE_SERVIDOR_TOKEN está posto (Vercel). Sem ele, ou se a função falhar,
// quem chama segue pelo caminho antigo (RPC com a chave anon), que funciona até à migração
// 20261220024300: assim nada pára enquanto o segredo e a função não estiverem no ar.
// Importado só por módulos "server-only" (debrief-ia.ts, link-entrada.ts).

export type Ambiente = Record<string, string | undefined>;
type Fetch = typeof fetch;

/** Resultado: `null` = não usado ou falhou (quem chama segue pelo caminho antigo). */
export type Resultado<T> = { valor: T } | null;

const SEGREDO_MINIMO = 32;
let emUsoAvisado = false;

/** O endereço e o segredo, se a função estiver configurada no site. */
export function configSiteServidor(env: Ambiente = process.env): { url: string; segredo: string; anon: string } | null {
  const base = env.SUPABASE_URL;
  const segredo = env.SITE_SERVIDOR_TOKEN?.trim();
  const anon = env.SUPABASE_ANON_KEY;
  if (!base?.startsWith("https://") || !anon || !segredo) return null;
  if (segredo.length < SEGREDO_MINIMO) {
    console.error("site-servidor: SITE_SERVIDOR_TOKEN curto demais; a usar o caminho antigo");
    return null;
  }
  return { url: `${base.replace(/\/+$/, "")}/functions/v1/site-servidor`, segredo, anon };
}

async function pedir(acao: string, dados: Record<string, string>, env: Ambiente, f: Fetch): Promise<Record<string, unknown> | null> {
  const cfg = configSiteServidor(env);
  if (!cfg) return null;
  try {
    const r = await f(cfg.url, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        // A prova é o segredo partilhado (a função publica-se com verify_jwt = false).
        Authorization: `Bearer ${cfg.segredo}`,
        apikey: cfg.anon,
      },
      body: JSON.stringify({ acao, ...dados }),
      signal: AbortSignal.timeout(5_000),
      cache: "no-store",
    });
    const corpo = (await r.json().catch(() => null)) as Record<string, unknown> | null;
    if (!r.ok || corpo?.ok !== true) {
      console.error("site-servidor: pedido recusado", acao, r.status);
      return null;
    }
    if (!emUsoAvisado) {
      // Sinal positivo para conferir antes da migração 20261220024300 (sem dados).
      emUsoAvisado = true;
      console.info("site-servidor: em uso");
    }
    return corpo;
  } catch {
    console.error("site-servidor: sem resposta", acao);
    return null;
  }
}

/** config_debrief_servidor pela função: `{ valor: dados | null }`, ou null para o caminho antigo. */
export async function configDebriefServidor(token: string, env: Ambiente = process.env, f: Fetch = fetch): Promise<Resultado<unknown>> {
  const c = await pedir("config-debrief", { token }, env, f);
  return c ? { valor: c.dados ?? null } : null;
}

/** limite_link pela função: `{ valor: true/false }`, ou null para o caminho antigo. */
export async function limiteLinkServidor(
  h: { ip_hash: string; par_hash: string; email_hash: string },
  env: Ambiente = process.env,
  f: Fetch = fetch,
): Promise<Resultado<boolean>> {
  const c = await pedir("limite-link", h, env, f);
  return c && typeof c.dentro === "boolean" ? { valor: c.dentro } : null;
}
