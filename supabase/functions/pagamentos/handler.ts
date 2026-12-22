// Pagamentos (passo 4.1): o site (servidor, com o JWT do piloto) pede o estado, um
// pagamento no Stripe Checkout ou o portal do cliente. O plano NÃO muda aqui: só o webhook
// o muda. Sem configuração (chave, preços, endereço do site): "em preparação".

import {
  type Antigos, formulario, lerSubscricao, localeCheckout, LUGARES_INCLUIDOS, LUGARES_MAX, type Periodo, periodoDoLugar, type Plano, planoDosItens,
  type Precos, urlStripe,
} from "../_shared/stripe.ts";

export interface Deps {
  configurado: boolean;
  /** A chave do Stripe é real. Em modo de teste só um Super Admin compra: com um cartão de teste
   *  qualquer piloto ficava com um plano pago sem pagar. */
  real: boolean;
  precos: Precos;
  /** Preços do Super Admin juntos com os segredos (ver juntarPrecos). Sem isto, só `precos`. */
  lerPrecos?(): Promise<{ precos: Precos; antigos: Antigos }>;
  /** Quem pede é Super Admin com 2FA (is_super_admin com o JWT dele). */
  eSuperAdmin?(): Promise<boolean>;
  /** Grava um preço novo (desativa o anterior do mesmo plano e período). `anterior`: o preço dos
   *  segredos que este substitui, para ficar no histórico. false se esse preço já era o ativo. */
  registarPreco?(adminId: string, plano: PlanoPreco, periodo: Periodo, valor: number, stripePreco: string,
    anterior: { id: string; valor: number } | null): Promise<boolean>;
  site: string | null;
  allow(id: string): Promise<boolean>;
  podeComprar(userId: string): Promise<{ estado: string; pais: string | null }>;
  /** Tem um lugar pago na equipa de outro piloto (já tem as funções do Pro por aí). */
  lugarPagoEquipa(userId: string): Promise<boolean>;
  cliente(userId: string): Promise<string | null>;
  ligarCliente(userId: string, cliente: string): Promise<string>;
  /** A subscrição do Stripe do plano Equipa deste piloto, ou null. Só lê. */
  subscricaoEquipa?(userId: string): Promise<string | null>;
  /** Antes de mudar os lugares do Equipa (4.4): estado, subscrição e período, membros atuais.
   *  Numa redução que passa, a base de dados deixa de aceitar entradas acima do pedido. */
  pedirLugares(userId: string, lugares: number): Promise<{ estado: string; subscricao: string | null; periodo: string | null; membros: number }>;
  /** O pedido ao Stripe falhou de certeza ou não mudou nada: volta a deixar entrar até aos
   *  lugares e larga o pedido da conta. */
  cancelarPedidoLugares(userId: string): Promise<void>;
  /** O pedido acabou (feito, ou sem se saber se o Stripe o aplicou): larga só o pedido da conta;
   *  o limite de entrada de uma redução fica até o webhook a aplicar (ou 1 hora). */
  fimPedidoLugares(userId: string): Promise<void>;
  /** POST à API do Stripe; devolve o estado HTTP e o JSON. */
  stripe(caminho: string, corpo: string, chaveIdempotencia?: string): Promise<{ status: number; json: unknown }>;
  /** GET de um preço à API do Stripe (a função guarda-o uns minutos). */
  precoStripe?(id: string): Promise<{ status: number; json: unknown }>;
  /** GET à API do Stripe. */
  stripeGet(caminho: string): Promise<{ status: number; json: unknown }>;
  agora: () => number;
  /** Código da língua (pt-PT…) de um caminho do site (pt, br…) de uma língua beta ou ativa do
   *  registo `public.linguas`, ou null (6.7). */
  linguaDoCaminho(caminho: string): Promise<string | null>;
}

/** O que tem preço no Super Admin: os planos e o lugar extra do Equipa. */
export type PlanoPreco = Plano | "lugar";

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
    deps = await comPrecos(deps);
    return r(200, {
      ok: true, configurado: deps.configurado && !!deps.site && await podeUsar(deps), modo: deps.real ? "real" : "teste",
      planos: {
        pro_mensal: !!deps.precos.pro_mensal, pro_anual: !!deps.precos.pro_anual,
        equipa_mensal: !!deps.precos.equipa_mensal, equipa_anual: !!deps.precos.equipa_anual,
        lugar_mensal: !!deps.precos.lugar_mensal, lugar_anual: !!deps.precos.lugar_anual,
      },
      lugares: { incluidos: LUGARES_INCLUIDOS, max: LUGARES_MAX },
    });
  }
  if (acao === "admin_preco") return await adminPreco(user.id, b, deps);
  if (acao === "lugares") return await lugares(user.id, b.lugares, { valor: b.valor, moeda: b.moeda, impostos: b.impostos }, await comPrecos(deps));
  if (acao === "precoLugar") return await precoLugar(user.id, await comPrecos(deps));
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
  if (!(await podeUsar(deps))) return r(503, { ok: false, erro: "em_preparacao" });
  deps = await comPrecos(deps);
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
  return res.status === 200 && url ? r(200, { ok: true, url }) : recusa("checkout", res);
}

/** Modo real: todos. Modo de teste: só Super Admins com 2FA. */
async function podeUsar(deps: Deps): Promise<boolean> {
  return deps.real || (!!deps.eSuperAdmin && await deps.eSuperAdmin());
}

type DepsComAntigos = Deps & { antigos?: Antigos };

/** Os preços a usar neste pedido: os do Super Admin (se a função os sabe ler) com os segredos. */
async function comPrecos(deps: Deps): Promise<DepsComAntigos> {
  if (!deps.lerPrecos) return deps;
  const { precos, antigos } = await deps.lerPrecos();
  return { ...deps, precos, antigos };
}

const PLANO_STRIPE: Record<PlanoPreco, string> = { pro: "LapsMate Pro", equipa: "LapsMate Equipa", lugar: "LapsMate Equipa: lugar extra" };

/** O Stripe recusou: fica nos registos o motivo (códigos do Stripe, nunca chaves). */
function recusa(onde: string, res: { status: number; json: unknown }): Resposta {
  const e = (res.json as { error?: Record<string, unknown> } | null)?.error;
  const texto = (v: unknown) => (typeof v === "string" ? v.slice(0, 60) : "-");
  console.error(`pagamentos: ${onde}: stripe ${res.status} ${texto(e?.type)} ${texto(e?.code)} ${texto(e?.param)}`);
  return r(502, { ok: false, erro: "stripe" });
}

const PRODUTO = /^prod_[A-Za-z0-9]{1,250}$/;

/** Super Admin (com 2FA): novo preço para um plano (ou o lugar extra do Equipa) e período. Cria um preço igual no Stripe
 *  (no produto do preço atual, ou no produto LapsMate do plano) e grava-o como o ativo; o
 *  anterior fica desativado (quem já paga continua no seu, no Stripe). Pedir o valor que já
 *  está em uso não cria nada no Stripe. */
async function adminPreco(userId: string, b: Record<string, unknown>, deps: Deps): Promise<Resposta> {
  if (!deps.eSuperAdmin || !deps.registarPreco || !(await deps.eSuperAdmin())) return r(403, { ok: false, erro: "admin" });
  const plano = b.plano;
  const periodo = b.periodo;
  const valor = b.valor;
  if ((plano !== "pro" && plano !== "equipa" && plano !== "lugar") || (periodo !== "mensal" && periodo !== "anual")
    || typeof valor !== "number" || !Number.isInteger(valor) || valor < 100 || valor > 10_000_000) {
    return r(400, { ok: false, erro: "pedido" });
  }
  if (!deps.configurado) return r(503, { ok: false, erro: "em_preparacao" });
  if (!(await deps.allow(userId))) return r(429, { ok: false, erro: "muitas" });
  const chave = `${plano}_${periodo}` as const;
  const intervalo = periodo === "mensal" ? "month" : "year";
  const atual = (await comPrecos(deps)).precos[chave] ?? null;
  let produto: string | null = null;
  let anterior: { id: string; valor: number } | null = null;
  if (atual) {
    const lido = await deps.stripeGet(`/v1/prices/${encodeURIComponent(atual)}?${formulario({ "expand[]": "product" })}`);
    // 404: o preço é de outra conta do Stripe (ex.: outra sandbox). Segue-se como sem preço.
    if (lido.status !== 200 && lido.status !== 404) return recusa("ler preço", lido);
    const p = lido.status === 200 ? lido.json as Record<string, unknown> | null : null;
    if (p) {
      const rec = p.recurring as Record<string, unknown> | null | undefined;
      const dentro = Number.isInteger(p.unit_amount) && (p.unit_amount as number) >= 100 && (p.unit_amount as number) <= 10_000_000;
      // Veio dos segredos: tem de ficar no histórico, senão quem o paga deixava de ser
      // reconhecido no dia em que o segredo saísse.
      if (atual === deps.precos[chave]) {
        if (!dentro || p.currency !== "eur") return r(409, { ok: false, erro: "preco_segredo" });
        anterior = { id: atual, valor: p.unit_amount as number };
      }
      const pr = p.product as Record<string, unknown> | null;
      const produtoAtivo = typeof pr?.id === "string" && pr.active === true;
      if (p.active === true && produtoAtivo && p.unit_amount === valor && p.currency === "eur" && p.tax_behavior === "inclusive"
        && rec?.interval === intervalo && (rec.interval_count ?? 1) === 1) {
        return r(200, { ok: true, mudou: await deps.registarPreco(userId, plano, periodo, valor, atual, null) });
      }
      if (produtoAtivo) produto = pr!.id as string;
    }
  }
  if (!produto) {
    // O produto LapsMate deste plano: procura-se pela marca nos metadados; se não existe, cria-se.
    const procura = await deps.stripeGet(`/v1/products/search?${formulario({ query: `metadata['lapsmate_plano']:'${plano}' AND active:'true'`, limit: 1 })}`);
    const lista = (procura.json as { data?: unknown[] } | null)?.data;
    if (procura.status !== 200 || !Array.isArray(lista)) return recusa("procurar produto", procura);
    const achado = (lista[0] as Record<string, unknown> | undefined)?.id;
    if (typeof achado === "string") {
      produto = achado;
    } else {
      const novo = await deps.stripe("/v1/products", formulario({ name: PLANO_STRIPE[plano], "metadata[lapsmate_plano]": plano }), `lapsmate-produto-${plano}`);
      const id = (novo.json as Record<string, unknown> | null)?.id;
      if (novo.status !== 200 || typeof id !== "string") return recusa("criar produto", novo);
      produto = id;
    }
  }
  if (!PRODUTO.test(produto)) return r(502, { ok: false, erro: "stripe" });
  // O mesmo pedido repetido (com o mesmo preço ativo) devolve o mesmo preço do Stripe.
  const res = await deps.stripe("/v1/prices", formulario({
    product: produto,
    currency: "eur",
    unit_amount: valor,
    "recurring[interval]": intervalo,
    "recurring[interval_count]": 1,
    tax_behavior: "inclusive",
    nickname: `${PLANO_STRIPE[plano]} ${periodo}`,
    "metadata[lapsmate_plano]": plano,
    "metadata[lapsmate_periodo]": periodo,
  }), `lapsmate-preco-${plano}-${periodo}-${valor}-${produto}-${atual ?? "nenhum"}`);
  const j = res.json as Record<string, unknown> | null;
  const id = j?.id;
  if (res.status !== 200 || typeof id !== "string" || !/^price_[A-Za-z0-9]{1,250}$/.test(id) || j?.unit_amount !== valor) {
    return recusa("criar preço", res);
  }
  return r(200, { ok: true, mudou: await deps.registarPreco(userId, plano, periodo, valor, id, anterior) });
}

const ESTADOS_LUGARES: Record<string, number> = { sem_plano: 409, pagamento: 409, membros: 409, em_curso: 409 };

/** Lugares do Equipa (4.4): o dono pede um total (3 a LUGARES_MAX). A mudança vai à
 *  subscrição no Stripe; os lugares só mudam aqui quando o webhook a ler. Aumentar cobra já a
 *  parte proporcional e só conta depois de pago (pending_if_incomplete); reduzir tem efeito já,
 *  sem crédito nem reembolso, e nunca abaixo dos membros atuais. Para aumentar, o site manda o
 *  preço por lugar que o dono viu (cêntimos, moeda e IVA incluído ou não): se o do Stripe for
 *  outro, não se cobra nada. Durante o período de teste não se aumenta (seriam lugares grátis
 *  que se podiam tirar antes de pagar). */
async function lugares(userId: string, pedido: unknown, visto: Record<string, unknown>, deps: Deps): Promise<Resposta> {
  if (typeof pedido !== "number" || !Number.isInteger(pedido) || pedido < LUGARES_INCLUIDOS || pedido > LUGARES_MAX) {
    return r(400, { ok: false, erro: "lugares" });
  }
  if (!deps.configurado) return r(503, { ok: false, erro: "em_preparacao" });
  if (!deps.precos.lugar_mensal && !deps.precos.lugar_anual) return r(503, { ok: false, erro: "em_preparacao" });
  if (!(await deps.allow(userId))) return r(429, { ok: false, erro: "muitas" });
  const p = await deps.pedirLugares(userId, pedido);
  if (Object.hasOwn(ESTADOS_LUGARES, p.estado)) {
    return r(ESTADOS_LUGARES[p.estado], { ok: false, erro: p.estado, ...(p.estado === "membros" ? { membros: p.membros } : {}) });
  }
  const periodo = p.periodo === "mensal" || p.periodo === "anual" ? p.periodo : null;
  const sub = typeof p.subscricao === "string" && /^sub_[A-Za-z0-9]{1,250}$/.test(p.subscricao) ? p.subscricao : null;
  if (p.estado !== "ok" || !periodo || !sub) {
    await deps.cancelarPedidoLugares(userId);
    return r(500, { ok: false, erro: "falhou" });
  }
  // A partir daqui, qualquer saída sem mudança no Stripe volta a deixar entrar até aos lugares.
  const desfazer = async (res: Resposta): Promise<Resposta> => {
    await deps.cancelarPedidoLugares(userId);
    return res;
  };
  try {
    const aVenda = deps.precos[`lugar_${periodo}`];
    if (!aVenda) return await desfazer(r(503, { ok: false, erro: "em_preparacao" }));
    const antigos = (deps as DepsComAntigos).antigos ?? {};
    // O Stripe é quem sabe: lê-se a subscrição agora, não o que a base de dados guardou.
    const lida = await deps.stripeGet(`/v1/subscriptions/${encodeURIComponent(sub)}`);
    if (lida.status !== 200) return await desfazer(r(502, { ok: false, erro: "stripe" }));
    const s = lerSubscricao(lida.json);
    const pp = s ? planoDosItens(s.itens, deps.precos, antigos) : null;
    if (!s || s.id !== sub || s.userId !== userId || !pp || pp.plano !== "equipa" || pp.periodo !== periodo
      || pp.lugares === null || (s.estadoStripe !== "active" && s.estadoStripe !== "trialing")) {
      return await desfazer(r(409, { ok: false, erro: "subscricao" }));
    }
    // Um aumento anterior ainda por pagar: primeiro paga-se (ou expira) esse.
    if (s.pendente) return await desfazer(r(409, { ok: false, erro: "pendente" }));
    if (pedido === pp.lugares) return await desfazer(r(200, { ok: true, mudou: false, lugares: pedido }));
    // Quem já tem lugares fica no preço que comprou, também nos que acrescenta (é o mesmo item).
    const extra = s.itens.find((i) => periodoDoLugar(i.preco, deps.precos, antigos) === periodo) ?? null;
    const doLugar = extra?.preco ?? aVenda;
    if (extra && !extra.id) return await desfazer(r(409, { ok: false, erro: "subscricao" }));
    const aumenta = pedido > pp.lugares;
    if (aumenta) {
      const preco = await lerPrecoLugar(deps, doLugar, periodo, true);
      if (!preco) return await desfazer(r(503, { ok: false, erro: "em_preparacao" }));
      if (visto.valor !== preco.valor || visto.moeda !== preco.moeda || visto.impostos !== preco.impostos) {
        return await desfazer(r(409, { ok: false, erro: "preco_mudou" }));
      }
      if (s.estadoStripe === "trialing") return await desfazer(r(409, { ok: false, erro: "em_teste" }));
    }
    const corpo = aumenta
      ? formulario({
        ...(extra ? { "items[0][id]": extra.id } : { "items[0][price]": doLugar }),
        "items[0][quantity]": pedido - LUGARES_INCLUIDOS,
        // Cobra já a diferença até ao fim do período; se o pagamento falhar, nada muda.
        proration_behavior: "always_invoice",
        payment_behavior: "pending_if_incomplete",
      })
      : formulario({
        "items[0][id]": extra!.id,
        ...(pedido === LUGARES_INCLUIDOS ? { "items[0][deleted]": true } : { "items[0][quantity]": pedido - LUGARES_INCLUIDOS }),
        // Sem crédito nem reembolso do que já foi pago (como no cancelamento).
        proration_behavior: "none",
      });
    const res = await deps.stripe(`/v1/subscriptions/${encodeURIComponent(sub)}`, corpo);
    if (res.status === 402) return await desfazer(r(402, { ok: false, erro: "cartao" }));
    // 4xx: o Stripe recusou, nada mudou. 5xx: não se sabe se aplicou; o limite de entrada fica.
    if (res.status >= 400 && res.status < 500) return await desfazer(r(502, { ok: false, erro: "stripe" }));
    if (res.status !== 200) {
      await deps.fimPedidoLugares(userId);
      return r(502, { ok: false, erro: "stripe" });
    }
    const pendente = !!(res.json as Record<string, unknown> | null)?.pending_update;
    // Numa redução, o limite de entrada fica até o webhook aplicar (ou 1 hora).
    if (aumenta) await deps.cancelarPedidoLugares(userId);
    else await deps.fimPedidoLugares(userId);
    return r(200, { ok: true, mudou: true, pendente, lugares: pedido });
  } catch (e) {
    // Pode ter falhado depois de o Stripe aplicar (ex.: tempo esgotado): não se tira o limite
    // de entrada de uma redução; larga-se só o pedido.
    await deps.fimPedidoLugares(userId).catch(() => {});
    throw e;
  }
}

type PrecoLugar = { valor: number; moeda: string; impostos: string };

/** Preço de um lugar extra, tal como está no Stripe: só preços ativos, em cêntimos inteiros e
 *  com o intervalo do período (1 mês ou 1 ano). null se não serve. */
async function lerPrecoLugar(deps: Deps, id: string | undefined, periodo: Periodo, fresco = false): Promise<PrecoLugar | null> {
  if (!id) return null;
  // Para cobrar lê-se sempre ao Stripe (nunca o guardado); para mostrar pode vir guardado.
  const res = await (deps.precoStripe && !fresco ? deps.precoStripe(id) : deps.stripeGet(`/v1/prices/${encodeURIComponent(id)}`));
  const p = res.status === 200 && res.json && typeof res.json === "object" ? res.json as Record<string, unknown> : null;
  const rec = p?.recurring && typeof p.recurring === "object" ? p.recurring as Record<string, unknown> : null;
  const intervalo = periodo === "mensal" ? "month" : "year";
  if (!p || p.id !== id || p.active !== true || !Number.isInteger(p.unit_amount) || (p.unit_amount as number) < 0
    || typeof p.currency !== "string" || !/^[a-z]{3}$/.test(p.currency)
    || rec?.interval !== intervalo || (rec.interval_count ?? 1) !== 1) return null;
  const impostos = p.tax_behavior === "inclusive" || p.tax_behavior === "exclusive" ? p.tax_behavior : "nd";
  return { valor: p.unit_amount as number, moeda: p.currency.toUpperCase(), impostos };
}

/** Os preços dos lugares extra, para o dono os ver antes de confirmar. Se já tem lugares a um preço
 *  antigo, mostra esse: é o que paga pelos que acrescentar. (Se a leitura falhar mostra-se o de
 *  venda; ao confirmar, `lugares` recusa um preço diferente do que vai cobrar.) */
async function precoLugar(userId: string, deps: DepsComAntigos): Promise<Resposta> {
  if (!deps.configurado) return r(503, { ok: false, erro: "em_preparacao" });
  const antigos = deps.antigos ?? {};
  let meu: { preco: string; periodo: Periodo } | null = null;
  if (deps.subscricaoEquipa && Object.values(antigos).some((x) => x.startsWith("lugar_"))) {
    const sub = await deps.subscricaoEquipa(userId);
    const lida = sub && /^sub_[A-Za-z0-9]{1,250}$/.test(sub) ? await deps.stripeGet(`/v1/subscriptions/${encodeURIComponent(sub)}`) : null;
    const s = lida?.status === 200 ? lerSubscricao(lida.json) : null;
    for (const i of s && s.userId === userId ? s.itens : []) {
      const periodo = periodoDoLugar(i.preco, deps.precos, antigos);
      if (periodo) meu = { preco: i.preco!, periodo };
    }
  }
  const out: Record<string, PrecoLugar> = {};
  for (const periodo of ["mensal", "anual"] as const) {
    const p = await lerPrecoLugar(deps, meu?.periodo === periodo ? meu.preco : deps.precos[`lugar_${periodo}`], periodo);
    if (p) out[periodo] = p;
  }
  return r(200, { ok: true, precos: out });
}
