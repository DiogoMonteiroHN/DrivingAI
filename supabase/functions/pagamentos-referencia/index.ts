// Função do Supabase (Deno), com verify_jwt desligado (verifica tudo por dentro):
// - POST /functions/v1/pagamentos-referencia, chamada pelo SERVIDOR do site com o JWT do piloto:
//   {acao: "criar", plano, periodo, metodo: "multibanco"|"mbway", telemovel?} | {acao: "verificar", id}
//   e, para Super Admins com 2FA, {acao: "admin_aviso"} | {acao: "admin_verificar"|"admin_simular", id};
// - GET|POST /functions/v1/pagamentos-referencia/aviso/ifthenpay e /aviso/eupago: aviso de pagamento.
// As chaves dos fornecedores vêm do Vault (Super Admin → Preços e métodos), nunca do ambiente.
// Ambiente: só o que o Supabase põe (SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_ROLE_KEY).

import { createClient } from "npm:@supabase/supabase-js@2";
import type { Chaves, Pedido, Resposta } from "../_shared/referencias.ts";
import { type AVerificar, aviso, type Deps, handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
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

function deps(eSuperAdmin: () => Promise<boolean>): Deps {
  return {
    base: `${URL_}/functions/v1/pagamentos-referencia`,
    agora: () => Date.now(),
    allow: permitir,
    eSuperAdmin,
    chaves: async (f, modo) => (await rpc("chaves_pagamento", { p_fornecedor: f, p_modo: modo })) as Chaves,
    async criar(user, plano, periodo, metodo) {
      const d = await rpc("criar_pagamento_referencia", { p_user: user, p_plano: plano, p_periodo: periodo, p_metodo: metodo });
      return (Array.isArray(d) ? d[0] : d) as Awaited<ReturnType<Deps["criar"]>>;
    },
    emitida: async (id, e) => (await rpc("referencia_emitida", {
      p_id: id, p_entidade: e.entidade, p_referencia: e.referencia, p_pedido: e.pedido_id, p_expira: e.expira_em,
    })) === true,
    async semPagamento(id, estado) { await rpc("referencia_sem_pagamento", { p_id: id, p_estado: estado }); },
    aVerificar: async (id, user) => (await rpc("referencia_a_verificar", { p_id: id, p_user: user })) as AVerificar | null,
    confirmar: async (id) => String(await rpc("confirmar_pagamento_referencia", { p_id: id })),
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
    const m = /\/aviso\/(ifthenpay|eupago)\/?$/.exec(url.pathname);
    if (m) {
      if (req.method !== "GET" && req.method !== "POST") return new Response(null, { status: 405 });
      const texto = req.method === "POST" ? await req.text() : "";
      if (texto.length > 20_000) return new Response(null, { status: 413 });
      let corpo: unknown = null;
      try { corpo = texto ? JSON.parse(texto) : null; } catch { /* sem corpo que sirva */ }
      const s = await aviso(m[1] as "ifthenpay" | "eupago", url.searchParams, corpo, deps(() => Promise.resolve(false)));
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
