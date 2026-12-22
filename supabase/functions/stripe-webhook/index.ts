// Função do Supabase (Deno): POST /functions/v1/stripe-webhook, chamada pelo Stripe.
// Sem JWT (verify_jwt desligado): a autenticação é a assinatura do Stripe.
// Ambiente (segredos da função, nunca no código): STRIPE_SECRET_KEY (sk_/rk_, de teste ou real),
// STRIPE_WEBHOOK_SECRET (whsec_..., do webhook do MESMO modo da chave), STRIPE_PRECO_PRO_MENSAL / _PRO_ANUAL / _EQUIPA_MENSAL /
// _EQUIPA_ANUAL e STRIPE_PRECO_LUGAR_MENSAL / _LUGAR_ANUAL (lugar extra do Equipa, 4.4)
// (price_...). O Supabase põe SUPABASE_URL e SUPABASE_SERVICE_ROLE_KEY.

import { createClient } from "npm:@supabase/supabase-js@2";
import { chaveReal, chaveStripe, formulario, juntarPrecos, lerPrecos, segredoWebhook } from "../_shared/stripe.ts";
import { handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const CHAVE = chaveStripe(Deno.env.get("STRIPE_SECRET_KEY"));
const SEGREDO = segredoWebhook(Deno.env.get("STRIPE_WEBHOOK_SECRET"));
const PRECOS = lerPrecos((k) => Deno.env.get(k));
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, { auth: { persistSession: false, autoRefreshToken: false } }) : null;
const MAX_CORPO = 256_000;

async function stripe(metodo: "GET" | "DELETE", caminho: string): Promise<Response> {
  return await fetch(`https://api.stripe.com${caminho}`, {
    method: metodo,
    headers: { Authorization: `Bearer ${CHAVE}`, "Content-Type": "application/x-www-form-urlencoded" },
    signal: AbortSignal.timeout(15_000),
  });
}

Deno.serve(async (req) => {
  if (req.method !== "POST") return new Response(null, { status: 405 });
  if (!admin || !CHAVE || !SEGREDO) {
    console.error("stripe-webhook: faltam segredos (STRIPE_SECRET_KEY, STRIPE_WEBHOOK_SECRET ou service role)");
    return new Response(JSON.stringify({ ok: false, erro: "em preparação" }), { status: 503 });
  }
  if (Number(req.headers.get("Content-Length") ?? "0") > MAX_CORPO) return new Response(null, { status: 413 });
  const corpo = await req.text();
  if (corpo.length > MAX_CORPO) return new Response(null, { status: 413 });
  const r = await handle(corpo, req.headers.get("Stripe-Signature"), {
    segredo: SEGREDO,
    real: chaveReal(CHAVE),
    precos: PRECOS,
    // Preços do Super Admin (tabela precos_planos), lidos em cada evento.
    async lerPrecos() {
      const { data, error } = await admin.rpc("precos_stripe");
      if (error) throw new Error(error.code ?? "rpc");
      return juntarPrecos(PRECOS, data);
    },
    agora: () => Date.now(),
    async buscarSubscricao(id) {
      const res = await stripe("GET", `/v1/subscriptions/${encodeURIComponent(id)}?${formulario({ "expand[]": "default_payment_method" })}`);
      if (res.status === 404) return null;
      if (!res.ok) throw new Error(`stripe ${res.status}`);
      return await res.json();
    },
    async cancelarSubscricao(id) {
      const res = await stripe("DELETE", `/v1/subscriptions/${encodeURIComponent(id)}?${formulario({ prorate: false })}`);
      if (!res.ok && res.status !== 404) throw new Error(`stripe ${res.status}`);
    },
    async paisVendavel(pais) {
      const { data, error } = await admin.rpc("pais_vendavel", { p_pais: pais });
      if (error) throw new Error(error.code ?? "rpc");
      return data === true;
    },
    async aplicar(a) {
      const { data, error } = await admin.rpc("aplicar_subscricao_stripe", {
        p_evento: a.evento, p_tipo: a.tipo, p_user: a.userId, p_customer: a.cliente, p_sub: a.subscricao,
        p_estado: a.estado, p_plano: a.plano, p_periodo: a.periodo, p_renova_em: a.renovaEm,
        p_cancelar_no_fim: a.cancelarNoFim, p_lido_em: a.lidoEm, p_lugares: a.lugares,
      });
      if (error) throw new Error(error.code ?? "rpc");
      return data;
    },
    async registarEvento(id, tipo, resultado) {
      const { data, error } = await admin.rpc("registar_evento_stripe", { p_evento: id, p_tipo: tipo, p_resultado: resultado });
      if (error) throw new Error(error.code ?? "rpc");
      return data === true;
    },
    async anomalia(evento, userId, motivo, detalhe) {
      const { error } = await admin.rpc("registar_anomalia_pagamento", { p_evento: evento, p_user: userId, p_motivo: motivo, p_detalhe: detalhe });
      if (error) throw new Error(error.code ?? "rpc");
    },
  });
  return new Response(JSON.stringify(r.corpo), { status: r.status, headers: { "Content-Type": "application/json" } });
});
