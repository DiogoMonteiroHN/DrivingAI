// Função do Supabase (Deno): POST /functions/v1/ligar-app, chamada pela app do PC (não pelo
// browser: sem CORS). A lógica está em handler.ts (testada sem Supabase).
// Ambiente (nunca no código): SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_ROLE_KEY.
//
// A sessão da app nasce aqui sem palavra-passe: o admin gera um link mágico (generateLink,
// NÃO envia e-mail) e troca-o logo por uma sessão (verifyOtp). A CONFIRMAR no primeiro
// deploy com uma conta de teste (incluindo uma conta com 2FA: a sessão da app fica aal1).

import { createClient } from "npm:@supabase/supabase-js@2";
import { type Deps, handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
const MAX_BYTES = 1_000;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json", "Cache-Control": "no-store" },
  });

// ⚠️ Limite por instância (as funções reiniciam): 20 pedidos de ligação por IP por hora.
const pedidos = new Map<string, number[]>();
const JANELA_MS = 60 * 60 * 1000;
function permitir(ip: string): boolean {
  const agora = Date.now();
  if (pedidos.size > 10_000) {
    for (const [k, v] of pedidos) if (v.every((x) => agora - x >= JANELA_MS)) pedidos.delete(k);
  }
  const t = (pedidos.get(ip) ?? []).filter((x) => agora - x < JANELA_MS);
  t.push(agora);
  pedidos.set(ip, t);
  return t.length <= 20;
}

/** IP do proxy de confiança (o último do x-forwarded-for; o primeiro vem do cliente). */
function ip(h: Headers): string {
  return (h.get("cf-connecting-ip") ?? h.get("x-real-ip") ??
    (h.get("x-forwarded-for") ?? "").split(",").at(-1) ?? "").trim() || "sem-ip";
}

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false, erro: "método não permitido" });
  if (!URL_ || !ANON || !admin) {
    console.error("ligar-app: faltam segredos da função");
    return json(500, { ok: false, erro: "serviço por configurar" });
  }
  const raw = await req.text().catch(() => "");
  if (raw.length > MAX_BYTES) return json(413, { ok: false, erro: "pedido grande demais" });
  let body: unknown = null;
  try {
    body = JSON.parse(raw);
  } catch {
    body = null;
  }
  if ((body as { acao?: unknown } | null)?.acao === "pedir" && !permitir(ip(req.headers))) {
    return json(429, { ok: false, erro: "demasiados pedidos; tenta mais tarde" });
  }

  const deps: Deps = {
    aleatorio: (n) => crypto.getRandomValues(new Uint8Array(n)),
    async sha256Hex(s) {
      const d = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s)));
      return Array.from(d, (b) => b.toString(16).padStart(2, "0")).join("");
    },
    async criar(deviceHash, userCode) {
      const { data, error } = await admin.rpc("criar_ligacao", { p_device_hash: deviceHash, p_user_code: userCode });
      if (error) throw error;
      return data === true;
    },
    async levantar(deviceHash) {
      const { data, error } = await admin.rpc("levantar_ligacao", { p_device_hash: deviceHash }).single();
      if (error) throw error;
      const r = data as { estado: string; piloto: string | null };
      return { estado: r.estado, piloto: r.piloto };
    },
    async sessao(piloto) {
      const { data: u } = await admin.auth.admin.getUserById(piloto);
      const email = u?.user?.email;
      if (!email) return null;
      const { data: link, error } = await admin.auth.admin.generateLink({ type: "magiclink", email });
      const hash = link?.properties?.hashed_token;
      if (error || !hash) return null;
      const anon = createClient(URL_, ANON, SEM_SESSAO);
      const { data: v } = await anon.auth.verifyOtp({ token_hash: hash, type: "email" });
      const s = v?.session;
      return s ? { access_token: s.access_token, refresh_token: s.refresh_token, expires_in: s.expires_in } : null;
    },
  };

  try {
    const r = await handle(body, deps);
    return json(r.status, r.body);
  } catch (e) {
    const code = (e as { code?: string } | null)?.code;
    if (code === "LR429") return json(429, { ok: false, erro: "demasiados pedidos; tenta mais tarde" });
    console.error("ligar-app: falhou", e instanceof Error ? e.message : code ?? "erro");
    return json(503, { ok: false, erro: "tenta mais tarde" });
  }
});
