// Pagamentos (passo 4.1): o site (servidor, com o JWT do piloto) pede o estado, um
// pagamento no Stripe Checkout ou o portal do cliente. O plano NÃO muda aqui: só o webhook
// o muda. Sem configuração (chave de teste, preços, endereço do site): "em preparação".

import { formulario, localeCheckout, type Periodo, type Plano, type Precos, urlStripe } from "../_shared/stripe.ts";

export interface Deps {
  configurado: boolean;
  precos: Precos;
  site: string | null;
  allow(id: string): Promise<boolean>;
  podeComprar(userId: string): Promise<{ estado: string; pais: string | null }>;
  /** Tem um lugar pago na equipa de outro piloto (já tem as funções do Pro por aí). */
  lugarPagoEquipa(userId: string): Promise<boolean>;
  cliente(userId: string): Promise<string | null>;
  ligarCliente(userId: string, cliente: string): Promise<string>;
  /** POST à API do Stripe; devolve o estado HTTP e o JSON. */
  stripe(caminho: string, corpo: string, chaveIdempotencia?: string): Promise<{ status: number; json: unknown }>;
  /** GET à API do Stripe. */
  stripeGet(caminho: string): Promise<{ status: number; json: unknown }>;
  agora: () => number;
  /** Código da língua (pt-PT…) de um caminho do site (pt, br…) de uma língua beta ou ativa do
   *  registo `public.linguas`, ou null (6.7). */
  linguaDoCaminho(caminho: string): Promise<string | null>;
}

/** Estados do Stripe que contam como "já tem uma subscrição" (não deixar pagar outra). */
const EM_CURSO = new Set(["active", "trialing", "past_due", "unpaid", "incomplete", "paused"]);

export type Resposta = { status: number; corpo: Record<string, unknown> };
const CAMINHO = /^[a-z]{2}$/;
const r = (status: number, corpo: Record<string, unknown>): Resposta => ({ status, corpo });

export async function handle(user: { id: string; email: string | null } | null, body: unknown, deps: Deps): Promise<Resposta> {
  if (!user) return r(401, { ok: false, erro: "sessao" });
  const b = body && typeof body === "object" ? body as Record<string, unknown> : {};
  const acao = b.acao;
  if (acao === "estado") {
    return r(200, {
      ok: true, configurado: deps.configurado && !!deps.site, modo: "teste",
      planos: {
        pro_mensal: !!deps.precos.pro_mensal, pro_anual: !!deps.precos.pro_anual,
        equipa_mensal: !!deps.precos.equipa_mensal, equipa_anual: !!deps.precos.equipa_anual,
      },
    });
  }
  if (acao !== "checkout" && acao !== "portal") return r(400, { ok: false, erro: "pedido" });
  const lang = typeof b.lang === "string" && CAMINHO.test(b.lang) ? b.lang : null;
  if (!lang) return r(400, { ok: false, erro: "pedido" });
  // Língua do registo (código pt-PT…) do caminho. O checkout só numa língua aberta (beta/ativa).
  // O portal (mudar o cartão, ver faturas, cancelar) nunca fica bloqueado pela língua: se o
  // caminho não for de uma língua aberta, ou o registo não responder, abre com a língua "auto".
  let codigoLingua: string | null;
  if (acao === "portal") {
    codigoLingua = await deps.linguaDoCaminho(lang).catch(() => null);
  } else {
    codigoLingua = await deps.linguaDoCaminho(lang);
    if (!codigoLingua) return r(400, { ok: false, erro: "pedido" });
  }
  if (!deps.configurado || !deps.site) return r(503, { ok: false, erro: "em_preparacao" });
  if (!(await deps.allow(user.id))) return r(429, { ok: false, erro: "muitas" });
  const voltar = `${deps.site}/${lang}/conta/plano`;

  if (acao === "portal") {
    const cliente = await deps.cliente(user.id);
    if (!cliente) return r(404, { ok: false, erro: "sem_cliente" });
    const res = await deps.stripe("/v1/billing_portal/sessions", formulario({ customer: cliente, return_url: voltar, locale: codigoLingua ? localeCheckout(codigoLingua) : "auto" }));
    const url = urlStripe((res.json as Record<string, unknown> | null)?.url);
    return res.status === 200 && url ? r(200, { ok: true, url }) : r(502, { ok: false, erro: "stripe" });
  }

  // Checkout: Pro ou Equipa (3 lugares, quantidade 1), mensal ou anual.
  const plano = b.plano as Plano;
  const periodo = b.periodo as Periodo;
  if ((plano !== "pro" && plano !== "equipa") || (periodo !== "mensal" && periodo !== "anual")) return r(400, { ok: false, erro: "plano" });
  const preco = deps.precos[`${plano}_${periodo}`];
  if (!preco) return r(503, { ok: false, erro: "em_preparacao" });
  const pode = await deps.podeComprar(user.id);
  if (pode.estado === "ja_tem") return r(409, { ok: false, erro: "ja_tem" });
  if (pode.estado === "pais") return r(403, { ok: false, erro: "pais" });
  if (pode.estado !== "ok") return r(403, { ok: false, erro: "perfil" });
  // Quem já tem um lugar pago numa equipa não paga o Pro outra vez (o Equipa, para ter a sua
  // própria equipa, continua possível).
  if (plano === "pro" && await deps.lugarPagoEquipa(user.id)) return r(409, { ok: false, erro: "lugar_equipa" });

  let cliente = await deps.cliente(user.id);
  if (!cliente) {
    const res = await deps.stripe("/v1/customers", formulario({
      email: user.email ?? undefined,
      "metadata[user_id]": user.id,
      "address[country]": pode.pais ?? undefined,
      // "auto" não é uma língua: sem língua do Stripe para esta, não se manda preferência.
      "preferred_locales[0]": localeCheckout(codigoLingua!) === "auto" ? undefined : localeCheckout(codigoLingua!),
    }), `lapsmate-cliente-${user.id}`);
    const id = (res.json as Record<string, unknown> | null)?.id;
    if (res.status !== 200 || typeof id !== "string" || !/^cus_[A-Za-z0-9]{1,250}$/.test(id)) {
      return r(502, { ok: false, erro: "stripe" });
    }
    cliente = await deps.ligarCliente(user.id, id);
  }
  // O Stripe é quem sabe: se o cliente já tem uma subscrição em curso (ex.: um pagamento
  // noutro separador que o webhook ainda não tratou), não se abre outro.
  const subs = await deps.stripeGet(`/v1/subscriptions?${formulario({ customer: cliente, status: "all", limit: 20 })}`);
  const lista = (subs.json as { data?: unknown[] } | null)?.data;
  if (subs.status !== 200 || !Array.isArray(lista)) return r(502, { ok: false, erro: "stripe" });
  if (lista.some((x) => EM_CURSO.has(String((x as Record<string, unknown>)?.status)))) return r(409, { ok: false, erro: "ja_tem" });
  // Páginas de pagamento ainda abertas deste cliente (ex.: noutro separador) fecham-se antes
  // de abrir outra, para não se pagarem duas subscrições.
  const abertas = await deps.stripeGet(`/v1/checkout/sessions?${formulario({ customer: cliente, status: "open", limit: 20 })}`);
  const lAbertas = (abertas.json as { data?: unknown[] } | null)?.data;
  if (abertas.status !== 200 || !Array.isArray(lAbertas)) return r(502, { ok: false, erro: "stripe" });
  for (const x of lAbertas) {
    const sid = (x as Record<string, unknown>)?.id;
    if (typeof sid === "string" && /^cs_[A-Za-z0-9_]{1,250}$/.test(sid)) {
      const e = await deps.stripe(`/v1/checkout/sessions/${encodeURIComponent(sid)}/expire`, "");
      if (e.status !== 200 && e.status !== 400) return r(502, { ok: false, erro: "stripe" });
    }
  }
  const res = await deps.stripe("/v1/checkout/sessions", formulario({
    // A sessão expira cedo (o mínimo do Stripe são 30 min) para não ficarem pagamentos abertos.
    expires_at: Math.floor(deps.agora() / 1000) + 30 * 60 + 60,
    mode: "subscription",
    customer: cliente,
    client_reference_id: user.id,
    "line_items[0][price]": preco,
    "line_items[0][quantity]": 1,
    "subscription_data[metadata][user_id]": user.id,
    "metadata[user_id]": user.id,
    "automatic_tax[enabled]": true,
    "customer_update[address]": "auto",
    "customer_update[name]": "auto",
    billing_address_collection: "required",
    "tax_id_collection[enabled]": true,
    locale: localeCheckout(codigoLingua!),
    success_url: `${voltar}?pagamento=ok`,
    cancel_url: `${voltar}?pagamento=cancelado`,
  }));
  const url = urlStripe((res.json as Record<string, unknown> | null)?.url);
  return res.status === 200 && url ? r(200, { ok: true, url }) : r(502, { ok: false, erro: "stripe" });
}
