// Função do Supabase (Deno), com verify_jwt desligado (verifica tudo por dentro): POST
// /functions/v1/faturacao, chamada pelo SERVIDOR do site com o JWT de um Super Admin com 2FA:
// {acao: "verificar"|"ensaiar", programa} | {acao: "moloni_ligar"} | {acao: "moloni_codigo", codigo}
// | {acao: "cartao"} | {acao: "emitir", id}. As credenciais do Vendus e do Moloni vêm do Vault.
// Ambiente: o que o Supabase põe, SITE_URL (volta do Moloni), STRIPE_SECRET_KEY e STRIPE_PRECO_*.
import { createClient } from "npm:@supabase/supabase-js@2";
import type { Pedido, Resposta } from "../_shared/faturacao.ts";
import { chaveReal, chaveStripe, juntarPrecos, lerPrecos, planoDoPreco } from "../_shared/stripe.ts";
import { type CompraRef, type Config, type Deps, handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const STRIPE = chaveStripe(Deno.env.get("STRIPE_SECRET_KEY"));
const PRECOS = lerPrecos((k) => Deno.env.get(k));
const VOLTA = (() => {
  try {
    const u = new URL(Deno.env.get("SITE_URL") ?? "");
    return u.protocol === "https:" ? `${u.origin}/pt/admin/pagamentos/moloni` : null;
  } catch {
    return null;
  }
})();
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
const json = (status: number, body: unknown) => new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

async function rpc(nome: string, args: Record<string, unknown>): Promise<unknown> {
  const { data, error } = await admin!.rpc(nome, args);
  if (error) throw new Error(`${nome} ${error.code ?? "rpc"}`);
  return data;
}

/** Os endereços do Moloni levam a sessão: nunca se escrevem nos registos, nem em erros. */
async function pedir(p: Pedido): Promise<Resposta> {
  let res: Response;
  try {
    res = await fetch(p.url, { method: p.metodo, headers: { Accept: "application/json", ...p.cabecalhos }, body: p.corpo, redirect: "error", signal: AbortSignal.timeout(20_000) });
  } catch {
    throw new Error(`sem resposta de ${new URL(p.url).hostname}`);
  }
  const texto = (await res.text()).slice(0, 2_000_000);
  try { return { status: res.status, json: JSON.parse(texto) }; } catch { return { status: res.status, json: texto.slice(0, 200) }; }
}

Deno.serve(async (req) => {
  if (!URL_ || !ANON || !admin) return json(500, { ok: false, erro: "configuracao" });
  if (req.method !== "POST") return json(405, { ok: false });
  if (Number(req.headers.get("Content-Length") ?? "0") > 4_000) return json(413, { ok: false });
  try {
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
    const deps: Deps = {
      agora: () => Date.now(),
      volta: VOLTA,
      async eSuperAdmin() {
        const { data, error } = await asUser.rpc("is_super_admin");
        return !error && data === true;
      },
      config: async (p) => (await rpc("programa_faturacao", { p_programa: p ?? null })) as Config | null,
      async guardarTokens(t) { await rpc("guardar_tokens_moloni", { p_tokens: JSON.stringify(t) }); },
      async marcar(p, nosso, nif) { await rpc("marcar_programa_faturacao", { p_programa: p, p_nosso: nosso, p_nif: nif }); },
      compra: async (id) => (await rpc("compra_a_faturar", { p_id: id })) as CompraRef | null,
      reservar: async (id, p, valor) => (await rpc("reservar_fatura", { p_id: id, p_programa: p, p_valor: valor })) as { resultado: string; tentativa?: string },
      confirmar: async (id, tentativa) => (await rpc("confirmar_reserva_fatura", { p_id: id, p_tentativa: tentativa })) === true,
      fechar: async (id, tentativa, quem, e) => (await rpc("fechar_fatura", {
        p_id: id, p_tentativa: tentativa, p_admin: quem, p_estado: e.estado, p_documento: e.documento ?? null, p_numero: e.numero ?? null, p_erro: e.motivo ?? null,
        p_valor_difere: e.valorDifere ?? false,
      })) === true,
      estados: async (ids) => (await rpc("estado_faturas", { p_ids: ids })) as Awaited<ReturnType<Deps["estados"]>>,
      // Só pagamentos a sério: com a chave de teste não há nada para faturar.
      stripe: STRIPE && chaveReal(STRIPE)
        ? (caminho) => pedir({ metodo: "GET", url: `https://api.stripe.com${caminho}`, cabecalhos: { Authorization: `Bearer ${STRIPE}` } })
        : null,
      async precoDe() {
        const { precos, antigos } = juntarPrecos(PRECOS, await rpc("precos_stripe", {}));
        return (preco) => {
          const p = planoDoPreco(preco, precos, antigos);
          if (p) return { tipo: "plano", ...p };
          const periodo = typeof preco === "string" ? (["mensal", "anual"] as const).find((x) => precos[`lugar_${x}`] === preco) : undefined;
          return periodo ? { tipo: "lugar", plano: "equipa", periodo } : null;
        };
      },
      pedir,
    };
    const s = await handle(user, body, deps);
    return json(s.status, s.corpo);
  } catch (e) {
    console.error("faturacao: falhou", e instanceof Error ? e.message.slice(0, 120) : "erro");
    return json(500, { ok: false, erro: "falhou" });
  }
});
