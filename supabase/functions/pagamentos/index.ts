// Função do Supabase (Deno): POST /functions/v1/pagamentos, chamada pelo SERVIDOR do site
// com o JWT do piloto (nunca pelo browser diretamente). Corpo: {acao: "estado"} ou
// {acao: "admin_preco", plano, periodo, valor (cêntimos)} (Super Admin com 2FA) ou
// {acao: "checkout", plano: "pro"|"equipa", periodo: "mensal"|"anual", lang} ou {acao: "portal", lang}
// ou {acao: "lugares", lugares: 3..20} ou {acao: "precoLugar"} (lugares do Equipa, 4.4; o preço
// vem do Super Admin, plano "lugar"; STRIPE_PRECO_LUGAR_* só enquanto lá não houver nenhum).
// Ambiente (segredos da função): STRIPE_SECRET_KEY (sk_/rk_, de teste ou real), STRIPE_WEBHOOK_SECRET, STRIPE_PRECO_*
// (price_...), SITE_URL (https://...). O Supabase põe SUPABASE_URL, SUPABASE_ANON_KEY e
// SUPABASE_SERVICE_ROLE_KEY.

import { createClient } from "npm:@supabase/supabase-js@2";
import { chaveReal, chaveStripe, juntarPrecos, lerPrecos, segredoWebhook } from "../_shared/stripe.ts";
import { handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const CHAVE = chaveStripe(Deno.env.get("STRIPE_SECRET_KEY"));
// Sem o segredo do webhook o plano nunca chegaria: não se abre o pagamento.
const WEBHOOK = segredoWebhook(Deno.env.get("STRIPE_WEBHOOK_SECRET"));
const PRECOS = lerPrecos((k) => Deno.env.get(k));
const SITE = (() => {
  try {
    const u = new URL(Deno.env.get("SITE_URL") ?? "");
    return u.protocol === "https:" ? u.origin : null;
  } catch {
    return null;
  }
})();
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;

// Limite por instância (as funções reiniciam): trava pedidos em série ao Stripe.
const pedidos = new Map<string, number[]>();
function permitir(id: string): boolean {
  const agora = Date.now();
  if (pedidos.size > 10_000) pedidos.clear();
  const t = (pedidos.get(id) ?? []).filter((x) => agora - x < 3_600_000);
  t.push(agora);
  pedidos.set(id, t);
  return t.length <= 20;
}

// Preços dos lugares extra lidos ao Stripe (10 min por instância): a página da equipa mostra-os.
const precosLidos = new Map<string, { em: number; r: { status: number; json: unknown } }>();

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false });
  if (!URL_ || !ANON || !admin) return json(500, { ok: false, erro: "configuracao" });
  if (Number(req.headers.get("Content-Length") ?? "0") > 4_000) return json(413, { ok: false });
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  if (!token) return json(401, { ok: false, erro: "sessao" });
  const asUser = createClient(URL_, ANON, { ...SEM_SESSAO, global: { headers: { Authorization: `Bearer ${token}` } } });
  const { data: u, error } = await asUser.auth.getUser(token);
  if (error && (error.status ?? 0) >= 500) return json(503, { ok: false, erro: "contas" });
  const user = u?.user && !u.user.is_anonymous ? { id: u.user.id, email: u.user.email ?? null } : null;
  const texto = await req.text();
  if (texto.length > 4_000) return json(413, { ok: false });
  let body: unknown = null;
  try {
    body = JSON.parse(texto);
  } catch {
    body = null;
  }
  const r = await handle(user, body, {
    configurado: !!CHAVE && !!WEBHOOK,
    real: chaveReal(CHAVE),
    precos: PRECOS,
    // Preços do Super Admin (tabela precos_planos), lidos em cada pedido que os usa.
    async lerPrecos() {
      const { data, error } = await admin.rpc("precos_stripe");
      if (error) throw new Error(error.code ?? "rpc");
      return juntarPrecos(PRECOS, data);
    },
    async eSuperAdmin() {
      // Com o JWT de quem pede: só é true para um Super Admin com o 2FA feito (aal2).
      const { data, error } = await asUser.rpc("is_super_admin");
      return !error && data === true;
    },
    async registarPreco(adminId, plano, periodo, valor, stripePreco, anterior) {
      const { data, error } = await admin.rpc("registar_preco_plano", {
        p_admin: adminId, p_plano: plano, p_periodo: periodo, p_valor: valor, p_stripe: stripePreco,
        p_anterior: anterior?.id ?? null, p_anterior_valor: anterior?.valor ?? null,
      });
      if (error) throw new Error(error.code ?? "rpc");
      return data === true;
    },
    site: SITE,
    allow: (id) => Promise.resolve(permitir(id)),
    async podeComprar(id) {
      const { data, error } = await admin.rpc("pode_comprar", { p_user: id });
      if (error) throw new Error(error.code ?? "rpc");
      const linha = Array.isArray(data) ? data[0] : data;
      return { estado: String(linha?.estado ?? "erro"), pais: typeof linha?.pais === "string" ? linha.pais : null };
    },
    async lugarPagoEquipa(id) {
      const { data, error } = await admin.rpc("tem_lugar_pago_equipa", { p_user: id });
      if (error || typeof data !== "boolean") throw new Error(error?.code ?? "rpc");
      return data;
    },
    async subscricaoEquipa(id) {
      const { data, error } = await admin.from("subscriptions").select("stripe_subscription_id").eq("user_id", id).eq("plano", "equipa").maybeSingle();
      if (error) throw new Error(error.code ?? "subscriptions");
      const s = (data as { stripe_subscription_id?: unknown } | null)?.stripe_subscription_id;
      return typeof s === "string" ? s : null;
    },
    async pedirLugares(id, lugares) {
      const { data, error } = await admin.rpc("pedir_lugares_equipa", { p_user: id, p_lugares: lugares });
      if (error) throw new Error(error.code ?? "rpc");
      const l = Array.isArray(data) ? data[0] : data;
      return {
        estado: String(l?.estado ?? "erro"),
        subscricao: typeof l?.subscricao === "string" ? l.subscricao : null,
        periodo: typeof l?.periodo === "string" ? l.periodo : null,
        membros: Number.isInteger(l?.membros) ? l.membros : 0,
      };
    },
    async cancelarPedidoLugares(id) {
      const { error } = await admin.rpc("cancelar_pedido_lugares", { p_user: id });
      if (error) throw new Error(error.code ?? "rpc");
    },
    async fimPedidoLugares(id) {
      const { error } = await admin.rpc("fim_pedido_lugares", { p_user: id });
      if (error) throw new Error(error.code ?? "rpc");
    },
    async cliente(id) {
      const { data, error } = await admin.rpc("cliente_stripe", { p_user: id });
      if (error) throw new Error(error.code ?? "rpc");
      return typeof data === "string" ? data : null;
    },
    async ligarCliente(id, cliente) {
      const { data, error } = await admin.rpc("ligar_cliente_stripe", { p_user: id, p_customer: cliente });
      if (error || typeof data !== "string") throw new Error(error?.code ?? "rpc");
      return data;
    },
    async stripe(caminho, corpo, chave) {
      const res = await fetch(`https://api.stripe.com${caminho}`, {
        method: "POST",
        headers: {
          Authorization: `Bearer ${CHAVE}`,
          "Content-Type": "application/x-www-form-urlencoded",
          ...(chave ? { "Idempotency-Key": chave } : {}),
        },
        body: corpo,
        signal: AbortSignal.timeout(15_000),
      });
      return { status: res.status, json: await res.json().catch(() => null) };
    },
    async precoStripe(id) {
      const guardado = precosLidos.get(id);
      // 10 min o que serve; 1 min um erro (para não perguntar ao Stripe a cada página aberta).
      if (guardado && Date.now() - guardado.em < (guardado.r.status === 200 ? 10 * 60_000 : 60_000)) return guardado.r;
      const res = await fetch(`https://api.stripe.com/v1/prices/${encodeURIComponent(id)}`, {
        headers: { Authorization: `Bearer ${CHAVE}` },
        signal: AbortSignal.timeout(15_000),
      });
      const lido = { status: res.status, json: await res.json().catch(() => null) };
      if (precosLidos.size > 100) precosLidos.clear();
      precosLidos.set(id, { em: Date.now(), r: lido });
      return lido;
    },
    async stripeGet(caminho) {
      const res = await fetch(`https://api.stripe.com${caminho}`, {
        headers: { Authorization: `Bearer ${CHAVE}` },
        signal: AbortSignal.timeout(15_000),
      });
      return { status: res.status, json: await res.json().catch(() => null) };
    },
    agora: () => Date.now(),
    async linguaDoCaminho(caminho) {
      const { data, error } = await admin.from("linguas").select("codigo").eq("caminho", caminho)
        .in("estado", ["beta", "ativa"]).maybeSingle();
      if (error) throw new Error(error.code ?? "linguas");
      const c = (data as { codigo?: unknown } | null)?.codigo;
      return typeof c === "string" && /^[a-z]{2}-[A-Z]{2}$/.test(c) ? c : null;
    },
  }).catch((e) => {
    console.error("pagamentos: falhou", e instanceof Error ? e.message.slice(0, 200) : "erro");
    return { status: 500, corpo: { ok: false, erro: "falhou" } };
  });
  return json(r.status, r.corpo);
});
