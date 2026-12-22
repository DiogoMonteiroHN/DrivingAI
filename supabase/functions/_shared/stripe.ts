// Stripe (passo 4.1): lógica sem rede, testada em Node e usada nas funções `pagamentos` e
// `stripe-webhook` (Deno). Sem SDK: a assinatura verifica-se com Web Crypto e a API chama-se
// com fetch (pedidos x-www-form-urlencoded, como a documentação do Stripe).

export type Plano = "pro" | "equipa";
export type Periodo = "mensal" | "anual";
export type Estado = "ativa" | "teste" | "pagamento_falhou" | "cancelada";

/** Preços do Stripe: os planos e o lugar extra do Equipa (4.4), cada um mensal e anual. */
export type Precos = Partial<Record<`${Plano | "lugar"}_${Periodo}`, string>>;

/** Plano Equipa: lugares incluídos (quantidade 1 do preço do Equipa) e o máximo total, com os
 *  lugares extra (decidido pelo Claude, 21/12/2026; o Diogo pode mudar). */
export const LUGARES_INCLUIDOS = 3;
export const LUGARES_MAX = 20;

export type ConfigStripe = {
  chave: string;
  segredoWebhook: string | null;
  precos: Precos;
};

const PRECO = /^price_[A-Za-z0-9]{1,250}$/;

/** Chave do Stripe, de teste ou real (modo real ligado pelo Diogo a 22/12/2026). */
export function chaveStripe(v: string | undefined | null): string | null {
  return typeof v === "string" && /^(sk|rk)_(test|live)_[A-Za-z0-9]{10,250}$/.test(v) ? v : null;
}

/** true se a chave cobra a sério. */
export function chaveReal(chave: string | null): boolean {
  return chave !== null && /^(sk|rk)_live_/.test(chave);
}

export function segredoWebhook(v: string | undefined | null): string | null {
  return typeof v === "string" && /^whsec_[A-Za-z0-9+/=]{10,250}$/.test(v) ? v : null;
}

/** Preços configurados (Pro, Equipa e lugar extra do Equipa, mensal e anual). */
export function lerPrecos(env: (k: string) => string | undefined): Precos {
  const p: Precos = {};
  for (const plano of ["pro", "equipa", "lugar"] as const) {
    for (const periodo of ["mensal", "anual"] as const) {
      const v = env(`STRIPE_PRECO_${plano.toUpperCase()}_${periodo.toUpperCase()}`);
      if (v && PRECO.test(v)) p[`${plano}_${periodo}`] = v;
    }
  }
  // O mesmo preço em dois planos é um erro de configuração: não se usa nenhum dos dois.
  const vistos = Object.values(p);
  for (const [k, v] of Object.entries(p)) {
    if (vistos.filter((x) => x === v).length > 1) delete p[k as keyof Precos];
  }
  return p;
}

/** Preços que já não se vendem mas que quem já paga ainda tem (código → plano_período, ou
 *  lugar_período no lugar extra). Vêm da tabela `precos_planos` (Super Admin). */
export type Antigos = Record<string, keyof Precos>;

/** Junta os segredos (STRIPE_PRECO_*) com os preços do Super Admin (`precos_stripe()`).
 *  Plano/período com linha ativa na base de dados: vende-se só esse preço (sem código do
 *  Stripe: não se vende). Sem linha ativa: o do segredo, como antes. Todos os outros códigos
 *  conhecidos (linhas desativadas e segredos substituídos) ficam em `antigos`. Um código em
 *  dois planos é um erro de configuração: não se usa. */
export function juntarPrecos(env: Precos, linhas: unknown): { precos: Precos; antigos: Antigos } {
  const precos: Precos = { ...env };
  const antigos: Antigos = {};
  const lidas = (Array.isArray(linhas) ? linhas : []).flatMap((l) => {
    const x = l && typeof l === "object" ? l as Record<string, unknown> : {};
    const ok = (x.plano === "pro" || x.plano === "equipa" || x.plano === "lugar") && (x.periodo === "mensal" || x.periodo === "anual")
      && typeof x.ativo === "boolean" && (x.stripe_preco === null || (typeof x.stripe_preco === "string" && PRECO.test(x.stripe_preco)));
    return ok ? [{ chave: `${x.plano}_${x.periodo}` as keyof Precos, preco: x.stripe_preco as string | null, ativo: x.ativo as boolean }] : [];
  });
  for (const l of lidas.filter((l) => l.ativo)) {
    const doSegredo = env[l.chave];
    if (doSegredo && doSegredo !== l.preco) antigos[doSegredo] = l.chave;
    if (l.preco) precos[l.chave] = l.preco;
    else delete precos[l.chave];
  }
  for (const l of lidas.filter((l) => !l.ativo && l.preco)) antigos[l.preco!] = l.chave;
  // Um código não pode ser de dois planos (nem ativo e antigo noutro plano).
  const usos = new Map<string, Set<string>>();
  const usar = (preco: string, chave: string) => usos.set(preco, (usos.get(preco) ?? new Set()).add(chave));
  for (const [k, v] of Object.entries(precos)) if (v) usar(v, k);
  for (const [v, k] of Object.entries(antigos)) usar(v, k);
  for (const [preco, chaves] of usos) {
    if (chaves.size < 2) continue;
    for (const k of Object.keys(precos) as (keyof Precos)[]) if (precos[k] === preco) delete precos[k];
    delete antigos[preco];
  }
  for (const [v, k] of Object.entries(antigos)) if (precos[k] === v) delete antigos[v];
  return { precos, antigos };
}

/** Plano e período de um preço configurado (null se o preço não é nosso). */
export function planoDoPreco(preco: unknown, precos: Precos, antigos: Antigos = {}): { plano: Plano; periodo: Periodo } | null {
  if (typeof preco !== "string") return null;
  if (Object.hasOwn(antigos, preco)) {
    if (antigos[preco].startsWith("lugar_")) return null;
    const [plano, periodo] = antigos[preco].split("_") as [Plano, Periodo];
    return { plano, periodo };
  }
  for (const [k, v] of Object.entries(precos)) {
    if (v === preco && !k.startsWith("lugar_")) {
      const [plano, periodo] = k.split("_") as [Plano, Periodo];
      return { plano, periodo };
    }
  }
  return null;
}

/** Período de um preço do lugar extra, o que se vende ou um antigo (null se não é de um lugar). */
export function periodoDoLugar(preco: unknown, precos: Precos, antigos: Antigos = {}): Periodo | null {
  if (typeof preco !== "string") return null;
  return (["mensal", "anual"] as const).find((p) =>
    precos[`lugar_${p}`] === preco || (Object.hasOwn(antigos, preco) && antigos[preco] === `lugar_${p}`)) ?? null;
}

export type Item = { id: string | null; preco: string | null; quantidade: number };

/** Plano, período e lugares de uma subscrição pelos seus itens (null se não é nossa):
 *  um item de um plano (quantidade 1) e, só no Equipa, no máximo um item "lugar extra" do
 *  mesmo período (quantidade 1 a LUGARES_MAX − LUGARES_INCLUIDOS). Qualquer outra coisa (outro
 *  preço, quantidades fora, dois itens do plano, lugar extra no Pro ou de outro período) não se
 *  aceita: fica como preço desconhecido. Lugares: null no Pro. */
export function planoDosItens(itens: Item[], precos: Precos, antigos: Antigos = {}):
  { plano: Plano; periodo: Periodo; lugares: number | null } | null {
  if (itens.length < 1 || itens.length > 2) return null;
  const planos = itens.map((i) => planoDoPreco(i.preco, precos, antigos));
  const iPlano = planos.findIndex((x) => x !== null);
  if (iPlano < 0 || planos.filter((x) => x !== null).length !== 1 || itens[iPlano].quantidade !== 1) return null;
  const pp = planos[iPlano]!;
  if (itens.length === 1) return { ...pp, lugares: pp.plano === "equipa" ? LUGARES_INCLUIDOS : null };
  const extra = itens[1 - iPlano];
  if (pp.plano !== "equipa" || periodoDoLugar(extra.preco, precos, antigos) !== pp.periodo) return null;
  if (!Number.isInteger(extra.quantidade) || extra.quantidade < 1 || extra.quantidade > LUGARES_MAX - LUGARES_INCLUIDOS) return null;
  return { ...pp, lugares: LUGARES_INCLUIDOS + extra.quantidade };
}

/** Estado do Stripe → o nosso. `incomplete` (primeiro pagamento por acabar) não conta. */
export function estadoDoStripe(s: unknown): Estado | null {
  switch (s) {
    case "active": return "ativa";
    case "trialing": return "teste";
    case "past_due":
    case "unpaid": return "pagamento_falhou";
    case "canceled":
    case "incomplete_expired":
    case "paused": return "cancelada";
    default: return null;
  }
}

const ID = (prefixo: string) => new RegExp(`^${prefixo}_[A-Za-z0-9]{1,250}$`);
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

export type Subscricao = {
  id: string;
  cliente: string;
  estadoStripe: string;
  preco: string | null;
  quantidade: number;
  /** Todos os itens (até 20), para o plano Equipa com lugares extra. */
  itens: Item[];
  /** Há uma mudança à espera de pagamento (payment_behavior=pending_if_incomplete). */
  pendente: boolean;
  renovaEm: string | null;
  cancelarNoFim: boolean;
  userId: string | null;
  /** País do cartão (se o método de pagamento vier expandido). */
  paisCartao: string | null;
};

/** Lê os campos que usamos de uma subscrição do Stripe (null se a forma não serve). */
export function lerSubscricao(o: unknown): Subscricao | null {
  if (!o || typeof o !== "object") return null;
  const s = o as Record<string, unknown>;
  if (s.object !== "subscription" || typeof s.id !== "string" || !ID("sub").test(s.id)) return null;
  const cliente = typeof s.customer === "string" ? s.customer
    : s.customer && typeof s.customer === "object" ? (s.customer as Record<string, unknown>).id : null;
  if (typeof cliente !== "string" || !ID("cus").test(cliente)) return null;
  if (typeof s.status !== "string") return null;
  const itens = (s.items as { data?: unknown[] } | undefined)?.data;
  const item = Array.isArray(itens) && itens.length === 1 ? itens[0] as Record<string, unknown> : null;
  const preco = item && item.price && typeof item.price === "object"
    ? (item.price as Record<string, unknown>).id : null;
  const quantidade = item && Number.isInteger(item.quantity) ? item.quantity as number : 1;
  if (Array.isArray(itens) && itens.length > 20) return null;
  const lista: Item[] = (Array.isArray(itens) ? itens : []).map((x) => {
    const i = x && typeof x === "object" ? x as Record<string, unknown> : {};
    const p = i.price && typeof i.price === "object" ? (i.price as Record<string, unknown>).id : null;
    return {
      id: typeof i.id === "string" && ID("si").test(i.id) ? i.id : null,
      preco: typeof p === "string" ? p : null,
      // Sem quantidade válida: 0 (nunca se aceita), em vez de supor 1.
      quantidade: Number.isInteger(i.quantity) ? i.quantity as number : 0,
    };
  });
  // Fim do período: na API nova está em cada item (o do plano; são todos iguais numa
  // subscrição); nas antigas, na subscrição.
  const fins = (Array.isArray(itens) ? itens : []).map((x) => (x as Record<string, unknown> | null)?.current_period_end)
    .filter((x): x is number => typeof x === "number");
  const fim = typeof item?.current_period_end === "number" ? item.current_period_end
    : fins.length > 0 ? Math.min(...fins)
    : typeof s.current_period_end === "number" ? s.current_period_end : null;
  const meta = s.metadata && typeof s.metadata === "object" ? s.metadata as Record<string, unknown> : {};
  const userId = typeof meta.user_id === "string" && UUID.test(meta.user_id) ? meta.user_id : null;
  const pm = s.default_payment_method && typeof s.default_payment_method === "object"
    ? s.default_payment_method as Record<string, unknown> : null;
  const cartao = pm?.card && typeof pm.card === "object" ? pm.card as Record<string, unknown> : null;
  const paisCartao = typeof cartao?.country === "string" && /^[A-Z]{2}$/.test(cartao.country) ? cartao.country : null;
  return {
    id: s.id,
    cliente,
    estadoStripe: s.status,
    preco: typeof preco === "string" ? preco : null,
    quantidade,
    itens: lista,
    pendente: s.pending_update !== null && s.pending_update !== undefined,
    renovaEm: fim ? new Date(fim * 1000).toISOString() : null,
    cancelarNoFim: s.cancel_at_period_end === true,
    userId,
    paisCartao,
  };
}

// ---------------------------------------------------------------------------------------
// Assinatura do webhook: cabeçalho "Stripe-Signature: t=<segundos>,v1=<hex>[,v1=...]";
// HMAC-SHA256 de "<t>.<corpo>" com o segredo whsec_ (o segredo inteiro, como texto).

function hexDe(b: ArrayBuffer): string {
  return [...new Uint8Array(b)].map((x) => x.toString(16).padStart(2, "0")).join("");
}

/** Comparação em tempo constante (para o mesmo comprimento). */
function iguais(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}

export async function assinar(corpo: string, t: number, segredo: string): Promise<string> {
  const chave = await crypto.subtle.importKey("raw", new TextEncoder().encode(segredo),
    { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  return hexDe(await crypto.subtle.sign("HMAC", chave, new TextEncoder().encode(`${t}.${corpo}`)));
}

/** true se a assinatura é válida e recente (tolerância em segundos, por omissão 5 min). */
export async function assinaturaValida(corpo: string, cabecalho: string | null, segredo: string,
  agoraS: number, tolerancia = 300): Promise<boolean> {
  if (!cabecalho || cabecalho.length > 2000) return false;
  let t: number | null = null;
  const v1: string[] = [];
  for (const parte of cabecalho.split(",")) {
    const [k, v] = parte.split("=", 2).map((x) => x?.trim());
    if (k === "t" && /^\d{1,12}$/.test(v ?? "")) t = Number(v);
    if (k === "v1" && /^[0-9a-f]{64}$/.test(v ?? "")) v1.push(v!);
  }
  if (t === null || v1.length === 0 || Math.abs(agoraS - t) > tolerancia) return false;
  const esperado = await assinar(corpo, t, segredo);
  return v1.some((v) => iguais(v, esperado));
}

/** Corpo x-www-form-urlencoded com chaves aninhadas (a[b][c]=v), como a API do Stripe. */
export function formulario(dados: Record<string, string | number | boolean | null | undefined>): string {
  const u = new URLSearchParams();
  for (const [k, v] of Object.entries(dados)) if (v !== null && v !== undefined) u.append(k, String(v));
  return u.toString();
}

/** Línguas do Stripe Checkout e do portal (documentação do Stripe, `locale`): com país, só estas;
 *  as outras vão só com a língua. */
const STRIPE_COM_PAIS = new Set(["pt-BR", "en-GB", "es-419", "fr-CA", "zh-HK", "zh-TW"]);
const STRIPE_LINGUAS = new Set([
  "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fil", "fr", "hr", "hu", "id", "it", "ja", "ko", "lt",
  "lv", "ms", "mt", "nb", "nl", "pl", "pt", "ro", "ru", "sk", "sl", "sv", "th", "tr", "vi", "zh",
]);

/** Língua do Checkout a partir do código da língua do site (registo `public.linguas`, ex.:
 *  pt-PT → "pt", pt-BR → "pt-BR", es-ES → "es", en-GB → "en-GB"); desconhecida → "auto". */
export function localeCheckout(codigo: string): string {
  if (STRIPE_COM_PAIS.has(codigo)) return codigo;
  const lingua = /^([a-z]{2,3})-[A-Z]{2}$/.exec(codigo)?.[1];
  return lingua && STRIPE_LINGUAS.has(lingua) ? lingua : "auto";
}

/** Só se aceita um endereço do Stripe para onde mandar o piloto. */
export function urlStripe(v: unknown): string | null {
  if (typeof v !== "string") return null;
  try {
    const u = new URL(v);
    return u.protocol === "https:" && (u.hostname === "checkout.stripe.com" || u.hostname === "billing.stripe.com")
      ? u.toString() : null;
  } catch {
    return null;
  }
}
