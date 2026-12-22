// Função do Supabase (Deno): POST /functions/v1/apagar-conta, chamada pelo SERVIDOR do site
// com o JWT do piloto. Corpo: {confirmacao: "<nome público>"} (ou a palavra pedida, se a
// conta não tem perfil). Apaga a conta de QUEM FAZ O PEDIDO e só dessa (ver handler.ts).
// Publicar com verify_jwt LIGADO (o gateway recusa pedidos sem JWT válido); por dentro
// verifica-se outra vez a sessão no Auth.
// Ambiente: STRIPE_SECRET_KEY (só sk_test_/rk_test_, como a `pagamentos`). O Supabase põe
// SUPABASE_URL, SUPABASE_ANON_KEY e SUPABASE_SERVICE_ROLE_KEY. Nenhum segredo no código.

import { createClient } from "npm:@supabase/supabase-js@2";
import { chaveTeste } from "../_shared/stripe.ts";
import { handle, type Utilizador } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const CHAVE = chaveTeste(Deno.env.get("STRIPE_SECRET_KEY"));
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;

// Limite por instância (as funções reiniciam): 10 tentativas por hora por conta (contas com
// muitos ficheiros podem precisar de repetir).
const pedidos = new Map<string, number[]>();
function permitir(id: string): boolean {
  const agora = Date.now();
  if (pedidos.size > 10_000) pedidos.clear();
  const t = (pedidos.get(id) ?? []).filter((x) => agora - x < 3_600_000);
  t.push(agora);
  pedidos.set(id, t);
  return t.length <= 10;
}

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

/** Corpo do JWT (já validado pelo Auth em getUser); só se leem `amr`, `aal` e `session_id`. */
function claims(token: string): Record<string, unknown> {
  try {
    const p = token.split(".")[1] ?? "";
    const b64 = p.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(p.length / 4) * 4, "=");
    const v = JSON.parse(new TextDecoder().decode(Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))));
    return v && typeof v === "object" ? v : {};
  } catch {
    return {};
  }
}

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false });
  if (!URL_ || !ANON || !admin) return json(500, { ok: false, erro: "configuracao" });
  if (Number(req.headers.get("Content-Length") ?? "0") > 2_000) return json(413, { ok: false });
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  if (!token) return json(401, { ok: false, erro: "sessao" });
  const asUser = createClient(URL_, ANON, { ...SEM_SESSAO, global: { headers: { Authorization: `Bearer ${token}` } } });
  const { data: u, error } = await asUser.auth.getUser(token);
  if (error && (error.status ?? 0) >= 500) return json(503, { ok: false, erro: "contas" });
  const c = claims(token);
  // O id vem SÓ da sessão validada pelo Auth (e tem de ser o mesmo do token).
  const user: Utilizador | null = u?.user && !u.user.is_anonymous && c.sub === u.user.id
    ? {
      id: u.user.id,
      amr: c.amr,
      sessao: c.session_id,
      aal: c.aal,
      tem2fa: (u.user.factors ?? []).some((f) => f.status === "verified"),
    }
    : null;
  const texto = await req.text();
  if (texto.length > 2_000) return json(413, { ok: false });
  let body: unknown = null;
  try {
    body = JSON.parse(texto);
  } catch {
    body = null;
  }
  const r = await handle(user, body, {
    allow: (id) => Promise.resolve(permitir(id)),
    async estado(id) {
      const { data, error } = await admin.rpc("apagar_conta_estado", { p_user: id });
      if (error || !data || typeof data !== "object") throw new Error(error?.code ?? "rpc");
      const d = data as Record<string, unknown>;
      const s = (k: string) => (typeof d[k] === "string" ? d[k] as string : null);
      return { nomePublico: s("nome_publico"), cliente: s("cliente"), subscricao: s("subscricao"), estadoSub: s("estado") };
    },
    async sessaoDeEntrada(id, sessao) {
      const { data, error } = await admin.rpc("sessao_de_entrada", { p_user: id, p_session: sessao });
      if (error) throw new Error(error.code ?? "rpc");
      return data === true;
    },
    stripeConfigurado: !!CHAVE,
    async stripe(metodo, caminho, corpo) {
      const res = await fetch(`https://api.stripe.com${caminho}`, {
        method: metodo,
        headers: {
          Authorization: `Bearer ${CHAVE}`,
          ...(metodo === "POST" ? { "Content-Type": "application/x-www-form-urlencoded" } : {}),
        },
        body: metodo === "POST" ? (corpo ?? "") : undefined,
        signal: AbortSignal.timeout(15_000),
      });
      return { status: res.status, json: await res.json().catch(() => null) };
    },
    async preparar(id) {
      const { data, error } = await admin.rpc("preparar_apagar_conta", { p_user: id });
      if (error) throw new Error(error.code ?? "rpc");
      return data;
    },
    async ficheiros(id, limite) {
      const { data, error } = await admin.rpc("ficheiros_da_conta", { p_user: id, p_limite: limite });
      if (error || !Array.isArray(data)) throw new Error(error?.code ?? "rpc");
      return data.map((x: { bucket: string; nome: string }) => ({ bucket: String(x.bucket), nome: String(x.nome) }));
    },
    async apagarFicheiros(bucket, nomes) {
      const { error } = await admin.storage.from(bucket).remove(nomes);
      return !error;
    },
    async apagarUtilizador(id) {
      const { error } = await admin.auth.admin.deleteUser(id);
      if (!error) return "ok";
      if (error.status === 404) return "nao_existe";
      throw new Error(error.code ?? "auth");
    },
    agora: () => Date.now(),
  }).catch((e) => {
    // Sem o id nem dados do piloto nos registos.
    console.error("apagar-conta: falhou", e instanceof Error ? e.message.slice(0, 200) : "erro");
    return { status: 500, corpo: { ok: false, erro: "falhou" } };
  });
  return json(r.status, r.corpo);
});
