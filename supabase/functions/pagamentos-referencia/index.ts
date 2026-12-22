// Função do Supabase (Deno), com verify_jwt desligado (verifica tudo por dentro):
// - POST /functions/v1/pagamentos-referencia, chamada pelo SERVIDOR do site com o JWT do piloto:
//   {acao: "criar", plano, periodo, metodo: "multibanco"|"mbway", telemovel?} | {acao: "verificar", id}
//   e, para Super Admins com 2FA, {acao: "admin_aviso"} | {acao: "admin_ronda"} | {acao: "admin_verificar"|"admin_simular", id};
// - GET|POST /functions/v1/pagamentos-referencia/aviso/ifthenpay e /aviso/eupago: aviso de pagamento.
// - POST /functions/v1/pagamentos-referencia/ronda (pg_cron): pergunta pelos pedidos por fechar. É
//   pública e não aceita dados: só olha para pedidos que a base de dados diz estarem na hora.
// As chaves dos fornecedores vêm do Vault (Super Admin → Preços e métodos), nunca do ambiente.
// Ambiente: o que o Supabase põe (SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_ROLE_KEY) e, se
// houver, STRIPE_SECRET_KEY (para fechar pagamentos com cartão deixados a meio).

import { createClient } from "npm:@supabase/supabase-js@2";
import type { Chaves, Pedido, Resposta } from "../_shared/referencias.ts";
import { chaveStripe, formulario } from "../_shared/stripe.ts";
import { type AVerificar, aviso, type Deps, handle, ronda } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const STRIPE = chaveStripe(Deno.env.get("STRIPE_SECRET_KEY"));
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;

// Limite por instância (as funções reiniciam); os limites a sério estão na base de dados.
const pedidos = new Map<string, number[]>();
function permitir(id: string): boolean {
  const agora = Date.now();
  if (pedidos.size > 10_000) pedidos.clear();
  const t = (pedidos.get(id) ?? []).filter((x) => agora - x < 600_000);
  t.push(agora);
  pedidos.set(id, t);
  return t.length <= 40;
}

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

async function rpc(nome: string, args: Record<string, unknown>): Promise<unknown> {
  const { data, error } = await admin!.rpc(nome, args);
  if (error) throw new Error(error.code ?? "rpc");
  return data;
}

async function pedir(p: Pedido): Promise<Resposta> {
  const res = await fetch(p.url, {
    method: p.metodo,
    headers: { Accept: "application/json", ...(p.corpo ? { "Content-Type": "application/json" } : {}), ...p.cabecalhos },
    body: p.corpo ? JSON.stringify(p.corpo) : undefined,
    redirect: "error",
    signal: AbortSignal.timeout(12_000),
  });
  const texto = (await res.text()).slice(0, 500_000);
  try {
    return { status: res.status, json: JSON.parse(texto) };
  } catch {
    return { status: res.status, json: texto };
  }
}

async function hashTelemovel(tel: string): Promise<string> {
  const te = new TextEncoder();
  const k = await crypto.subtle.importKey("raw", te.encode(SERVICE!), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const h = await crypto.subtle.sign("HMAC", k, te.encode(`lapsmate-mbway:${tel}`));
  return [...new Uint8Array(h)].map((x) => x.toString(16).padStart(2, "0")).join("");
}

async function fecharCheckouts(user: string): Promise<void> {
  if (!STRIPE) return;
  const cliente = await rpc("cliente_stripe", { p_user: user });
  if (typeof cliente !== "string") return;
  const pedido = async (metodo: string, caminho: string) => {
    const res = await fetch(`https://api.stripe.com${caminho}`, {
      method: metodo, headers: { Authorization: `Bearer ${STRIPE}`, "Content-Type": "application/x-www-form-urlencoded" }, signal: AbortSignal.timeout(5_000),
    });
    if (!res.ok && res.status !== 400) throw new Error(`stripe ${res.status}`);
    return await res.json().catch(() => null) as { data?: { id?: unknown }[] } | null;
  };
  const abertas = await pedido("GET", `/v1/checkout/sessions?${formulario({ customer: cliente, status: "open", limit: 20 })}`);
  for (const x of abertas?.data ?? []) {
    if (typeof x.id === "string" && /^cs_[A-Za-z0-9_]{1,250}$/.test(x.id)) await pedido("POST", `/v1/checkout/sessions/${encodeURIComponent(x.id)}/expire`);
  }
}

function deps(eSuperAdmin: () => Promise<boolean>): Deps {
  return {
    base: `${URL_}/functions/v1/pagamentos-referencia`,
    agora: () => Date.now(),
    allow: permitir,
    eSuperAdmin,
    chaves: async (f, modo) => (await rpc("chaves_pagamento", { p_fornecedor: f, p_modo: modo })) as Chaves,
    hashTelemovel,
    fecharCheckouts,
    async criar(user, plano, periodo, metodo, hash) {
      const d = await rpc("criar_pagamento_referencia", { p_user: user, p_plano: plano, p_periodo: periodo, p_metodo: metodo, p_telemovel: hash });
      return (Array.isArray(d) ? d[0] : d) as Awaited<ReturnType<Deps["criar"]>>;
    },
    emitida: async (id, e) => (await rpc("referencia_emitida", {
      p_id: id, p_entidade: e.entidade, p_referencia: e.referencia, p_pedido: e.pedido_id, p_expira: e.expira_em,
    })) === true,
    async semPagamento(id, estado) { await rpc("referencia_sem_pagamento", { p_id: id, p_estado: estado }); },
    aVerificar: async (id, user) => (await rpc("referencia_a_verificar", { p_id: id, p_user: user })) as AVerificar | null,
    confirmar: async (id) => String(await rpc("confirmar_pagamento_referencia", { p_id: id })),
    async consultada(id) { await rpc("referencia_consultada", { p_id: id }); },
    aRever: async () => ((await rpc("referencias_a_rever", { p_max: 25 })) ?? []) as string[],
    reembolso: async (id) => (await rpc("reembolso_referencia", { p_id: id })) === true,
    async guardarEndereco(url) { await rpc("guardar_endereco_referencias", { p_endereco: url }); },
    chaveAviso: async () => String(await rpc("chave_aviso_ifthenpay", {})),
    async marcarAviso(ativo) { await rpc("marcar_aviso_ifthenpay", { p_ativo: ativo }); },
    pedir,
  };
}

Deno.serve(async (req) => {
  if (!URL_ || !ANON || !admin) return json(500, { ok: false, erro: "configuracao" });
  const url = new URL(req.url);
  if (Number(req.headers.get("Content-Length") ?? "0") > 20_000) return json(413, { ok: false });
  try {
    const ninguem = () => Promise.resolve(false);
    if (/\/ronda\/?$/.test(url.pathname)) {
      if (req.method !== "POST") return new Response(null, { status: 405 });
      await ronda(deps(ninguem));
      return new Response(null, { status: 204 });
    }
    const m = /\/aviso\/(ifthenpay|eupago)\/?$/.exec(url.pathname);
    if (m) {
      if (req.method !== "GET" && req.method !== "POST") return new Response(null, { status: 405 });
      const texto = req.method === "POST" ? await req.text() : "";
      if (texto.length > 20_000) return new Response(null, { status: 413 });
      let corpo: unknown = null;
      try { corpo = texto ? JSON.parse(texto) : null; } catch { /* sem corpo que sirva */ }
      const s = await aviso(m[1] as "ifthenpay" | "eupago", url.searchParams, corpo, deps(ninguem));
      return new Response(null, { status: s });
    }
    if (req.method !== "POST") return json(405, { ok: false });
    const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
    if (!token) return json(401, { ok: false, erro: "sessao" });
    const asUser = createClient(URL_, ANON, { ...SEM_SESSAO, global: { headers: { Authorization: `Bearer ${token}` } } });
    const { data: u, error } = await asUser.auth.getUser(token);
    if (error && (error.status ?? 0) >= 500) return json(503, { ok: false, erro: "contas" });
    const user = u?.user && !u.user.is_anonymous ? { id: u.user.id } : null;
    const texto = await req.text();
    if (texto.length > 4_000) return json(413, { ok: false });
    let body: unknown = null;
    try { body = JSON.parse(texto); } catch { /* pedido inválido */ }
    const r = await handle(user, body, deps(async () => {
      // Com o JWT de quem pede: só é true para um Super Admin com o 2FA feito (aal2).
      const { data, error } = await asUser.rpc("is_super_admin");
      return !error && data === true;
    }));
    return json(r.status, r.corpo);
  } catch (e) {
    const codigo = e instanceof Error ? e.message.slice(0, 120) : "erro";
    if (codigo === "LR429") return json(429, { ok: false, erro: "muitas" });
    console.error("pagamentos-referencia: falhou", codigo);
    return json(500, { ok: false, erro: "falhou" });
  }
});
