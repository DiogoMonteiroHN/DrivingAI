// Pedidos ao Supabase que só o servidor do site faz (chave do debrief e limites do link de
// entrada) pela função site-servidor, em vez de chamar as funções da base de dados com a
// chave anon (auditoria de 21/12, docs/auditoria/2026-12-21-producao.md).
//
// É o único caminho: desde a migração 20261220024300 a chave anon já não executa
// config_debrief_servidor nem limite_link. Sem SITE_SERVIDOR_TOKEN (Vercel e segredos das
// funções), o debrief fica sem a chave do painel e o link de entrada responde "indisponível".
// Importado só por módulos "server-only" (debrief-ia.ts, link-entrada.ts).

export type Ambiente = Record<string, string | undefined>;
type Fetch = typeof fetch;

/** Resultado: `null` = por configurar ou falhou (quem chama trata como indisponível). */
export type Resultado<T> = { valor: T } | null;

const SEGREDO_MINIMO = 32;

/** O endereço e o segredo, se a função estiver configurada no site. */
export function configSiteServidor(env: Ambiente = process.env): { url: string; segredo: string; anon: string } | null {
  const base = env.SUPABASE_URL;
  const segredo = env.SITE_SERVIDOR_TOKEN?.trim();
  const anon = env.SUPABASE_ANON_KEY;
  if (!base?.startsWith("https://") || !anon) return null;
  if (!segredo) {
    console.error("site-servidor: falta SITE_SERVIDOR_TOKEN");
    return null;
  }
  if (segredo.length < SEGREDO_MINIMO) {
    console.error("site-servidor: SITE_SERVIDOR_TOKEN curto demais");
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
    return corpo;
  } catch {
    console.error("site-servidor: sem resposta", acao);
    return null;
  }
}

/** config_debrief_servidor pela função: `{ valor: dados | null }` (null = código errado), ou null se falhou. */
export async function configDebriefServidor(token: string, env: Ambiente = process.env, f: Fetch = fetch): Promise<Resultado<unknown>> {
  const c = await pedir("config-debrief", { token }, env, f);
  return c ? { valor: c.dados ?? null } : null;
}

/** limite_link pela função: `{ valor: true/false }`, ou null se falhou. */
export async function limiteLinkServidor(
  h: { ip_hash: string; par_hash: string; email_hash: string },
  env: Ambiente = process.env,
  f: Fetch = fetch,
): Promise<Resultado<boolean>> {
  const c = await pedir("limite-link", h, env, f);
  return c && typeof c.dentro === "boolean" ? { valor: c.dentro } : null;
}

/** limite_link_enviado pela função: o Auth aceitou o envio. false se falhou (já registado). */
export async function linkEnviadoServidor(email_hash: string, env: Ambiente = process.env, f: Fetch = fetch): Promise<boolean> {
  return (await pedir("link-enviado", { email_hash }, env, f)) !== null;
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** O id da sessão num token que o Auth acabou de devolver (não valida a assinatura). */
export function sessaoDoToken(token: string): string | null {
  try {
    const c = JSON.parse(Buffer.from(token.split(".")[1] ?? "", "base64url").toString("utf8")) as { session_id?: unknown };
    return typeof c.session_id === "string" && UUID.test(c.session_id) ? c.session_id : null;
  } catch {
    return null;
  }
}

/** registar_2fa pela função: este desafio foi criado pelo site (antes de verificar o código). */
export async function registar2faServidor(
  d: { user: string; desafio: string },
  env: Ambiente = process.env,
  f: Fetch = fetch,
): Promise<boolean> {
  const c = await pedir("registar-2fa", d, env, f);
  return c?.registado === true;
}

/** marcar_2fa pela função: o segundo passo desta sessão foi feito pelo site. */
export async function marcar2faServidor(
  d: { user: string; session: string; desafio: string },
  env: Ambiente = process.env,
  f: Fetch = fetch,
): Promise<boolean> {
  const c = await pedir("marcar-2fa", d, env, f);
  return c?.marcada === true;
}
