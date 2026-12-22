// Webhook do Stripe (passo 4.1): única fonte de verdade do plano do piloto.
// 1) assinatura verificada; 2) a subscrição volta a ler-se ao Stripe (não se confia na
// ordem nem no conteúdo do evento); 3) a base de dados aplica de forma idempotente.
// Respostas: 400 assinatura/forma inválida; 500 falha nossa ou do Stripe; 200 tratado ou
// ignorado. O Stripe volta a tentar tudo o que não é 2xx (o 400 também, até desistir).

import { type Antigos, assinaturaValida, estadoDoStripe, lerSubscricao, planoDosItens, type Precos } from "../_shared/stripe.ts";

export type Resultado = "aplicado" | "repetido" | "antigo" | "anomalia";

export interface Deps {
  segredo: string;
  /** A chave do Stripe é real (cobra a sério). */
  real: boolean;
  precos: Precos;
  /** Preços do Super Admin juntos com os segredos (ver juntarPrecos). Lança se a base de
   *  dados não responder: o evento falha e o Stripe volta a tentar. Sem isto, só `precos`. */
  lerPrecos?(): Promise<{ precos: Precos; antigos: Antigos }>;
  agora: () => number;
  /** A subscrição tal como está agora no Stripe (null se não existe). Lança se falhar. */
  buscarSubscricao(id: string): Promise<unknown | null>;
  cancelarSubscricao(id: string): Promise<void>;
  paisVendavel(pais: string): Promise<boolean>;
  aplicar(a: {
    evento: string; tipo: string; userId: string | null; cliente: string; subscricao: string;
    estado: string; plano: string | null; periodo: string | null; renovaEm: string | null; cancelarNoFim: boolean; lidoEm: string;
    /** Lugares do Equipa (3 incluídos + extra); null no Pro e quando o preço não é nosso. */
    lugares: number | null;
  }): Promise<Resultado>;
  /** Regista um evento sem efeito no plano; true se é novo. */
  registarEvento(id: string, tipo: string, resultado: "ignorado" | "anomalia"): Promise<boolean>;
  anomalia(evento: string, userId: string | null, motivo: string, detalhe: Record<string, unknown>): Promise<void>;
}

export type Resposta = { status: number; corpo: { ok: boolean; resultado?: string; erro?: string } };

const EVT = /^evt_[A-Za-z0-9]{1,250}$/;
const SUB = /^sub_[A-Za-z0-9]{1,250}$/;
const TIPOS_SUBSCRICAO = new Set([
  "customer.subscription.created", "customer.subscription.updated", "customer.subscription.deleted",
  "customer.subscription.paused", "customer.subscription.resumed",
]);
const TIPOS_FATURA = new Set(["invoice.paid", "invoice.payment_failed"]);
/** Dinheiro devolvido: não muda o plano sozinho (decisão do Diogo), fica para ver no Super Admin. */
const TIPOS_DINHEIRO: Record<string, string> = { "charge.refunded": "reembolso", "charge.dispute.created": "disputa" };

const ok = (resultado: string): Resposta => ({ status: 200, corpo: { ok: true, resultado } });
const falha = (status: number, erro: string): Resposta => ({ status, corpo: { ok: false, erro } });

function objeto(v: unknown): Record<string, unknown> | null {
  return v && typeof v === "object" && !Array.isArray(v) ? v as Record<string, unknown> : null;
}

/** Id da subscrição a que o evento diz respeito (null se não tem). */
function subscricaoDoEvento(tipo: string, o: Record<string, unknown>): string | null {
  const s = (v: unknown) => (typeof v === "string" && SUB.test(v) ? v
    : objeto(v) && typeof objeto(v)!.id === "string" && SUB.test(objeto(v)!.id as string) ? objeto(v)!.id as string : null);
  if (TIPOS_SUBSCRICAO.has(tipo)) return s(o.id);
  if (tipo === "checkout.session.completed") return o.mode === "subscription" ? s(o.subscription) : null;
  if (TIPOS_FATURA.has(tipo)) {
    // API nova: parent.subscription_details.subscription; antigas: subscription.
    const pai = objeto(objeto(o.parent)?.subscription_details);
    return s(pai?.subscription) ?? s(o.subscription);
  }
  return null;
}

export async function handle(corpo: string, assinatura: string | null, deps: Deps): Promise<Resposta> {
  if (!(await assinaturaValida(corpo, assinatura, deps.segredo, Math.floor(deps.agora() / 1000)))) {
    return falha(400, "assinatura inválida");
  }
  let ev: Record<string, unknown> | null = null;
  try {
    ev = objeto(JSON.parse(corpo));
  } catch {
    ev = null;
  }
  const id = ev?.id;
  const tipo = ev?.type;
  const o = objeto(objeto(ev?.data)?.object);
  if (typeof id !== "string" || !EVT.test(id) || typeof tipo !== "string" || tipo.length > 100 || !o) {
    return falha(400, "evento inválido");
  }
  // Só eventos do modo da chave: um de teste nunca dá um plano com a chave real (nem ao contrário).
  if ((ev?.livemode === true) !== deps.real) {
    console.error(`stripe-webhook: evento de outro modo ignorado (chave ${deps.real ? "real" : "de teste"})`);
    return ok("ignorado");
  }
  try {
    if (TIPOS_DINHEIRO[tipo]) {
      const texto = (v: unknown, re: RegExp) => (typeof v === "string" && re.test(v) ? v : null);
      await deps.anomalia(id, null, TIPOS_DINHEIRO[tipo], {
        cliente: texto(o.customer, /^cus_[A-Za-z0-9]{1,250}$/),
        pagamento: texto(o.id, /^(ch|dp|du)_[A-Za-z0-9]{1,250}$/) ?? texto(o.charge, /^ch_[A-Za-z0-9]{1,250}$/),
        valor: Number.isInteger(o.amount_refunded) ? o.amount_refunded : Number.isInteger(o.amount) ? o.amount : null,
      });
      await deps.registarEvento(id, tipo, "anomalia");
      return ok("anomalia");
    }
    const sub = subscricaoDoEvento(tipo, o);
    if (!sub) {
      await deps.registarEvento(id, tipo, "ignorado");
      return ok("ignorado");
    }
    // A hora da leitura é a de ANTES de perguntar: uma resposta lenta não passa à frente de
    // uma leitura que começou depois.
    const lidoEm = new Date(deps.agora()).toISOString();
    const fresca = await deps.buscarSubscricao(sub);
    if (fresca === null) {
      await deps.registarEvento(id, tipo, "ignorado");
      return ok("ignorado");
    }
    const s = lerSubscricao(fresca);
    if (!s) return falha(500, "subscrição com forma inesperada");
    let estado = estadoDoStripe(s.estadoStripe);
    // Só se vende onde a loja está aberta: um pagamento com morada de faturação de fora
    // cancela a subscrição de imediato (o reembolso, se houver, faz-se à mão).
    if (tipo === "checkout.session.completed") {
      const pais = objeto(objeto(o.customer_details)?.address)?.country;
      if (typeof pais !== "string" || !/^[A-Z]{2}$/.test(pais) || !(await deps.paisVendavel(pais))) {
        // Já cancelada (ex.: o Stripe reenviou o evento): não se volta a cancelar.
        if (s.estadoStripe !== "canceled" && s.estadoStripe !== "incomplete_expired") await deps.cancelarSubscricao(sub);
        await deps.anomalia(id, s.userId, "pais_nao_vendavel", { subscricao: sub, pais: typeof pais === "string" ? pais.slice(0, 2) : null });
        estado = "cancelada";
      } else if (s.paisCartao && !(await deps.paisVendavel(s.paisCartao))) {
        // País do cartão de fora: regista-se, não se bloqueia (PLANO §4.21; decisão do Diogo).
        await deps.anomalia(id, s.userId, "pais_cartao", { subscricao: sub, pais: s.paisCartao });
      }
    }
    if (!estado) {
      // Ex.: primeiro pagamento ainda por acabar ("incomplete"): espera pelo próximo evento.
      await deps.registarEvento(id, tipo, "ignorado");
      return ok("ignorado");
    }
    // Plano pelos itens: o do plano (quantidade 1) e, no Equipa, os lugares extra (4.4).
    const conhecidos = deps.lerPrecos ? await deps.lerPrecos() : { precos: deps.precos, antigos: {} };
    const pp = planoDosItens(s.itens, conhecidos.precos, conhecidos.antigos);
    const desce = estado === "cancelada" || estado === "pagamento_falhou";
    if (!pp) {
      // A anomalia regista-se sempre (o índice da base de dados não a repete).
      await deps.anomalia(id, s.userId, "preco_desconhecido", {
        subscricao: s.id, itens: s.itens.slice(0, 5).map((i) => ({ preco: i.preco, quantidade: i.quantidade })),
      });
      if (!desce) {
        // Subir exige um preço nosso; descer nunca fica preso por causa do preço.
        await deps.registarEvento(id, tipo, "anomalia");
        return ok("anomalia");
      }
    }
    const r = await deps.aplicar({
      evento: id, tipo, userId: s.userId, cliente: s.cliente, subscricao: s.id, estado,
      plano: pp ? pp.plano : null, periodo: pp ? pp.periodo : null, renovaEm: s.renovaEm, cancelarNoFim: s.cancelarNoFim,
      lidoEm, lugares: pp ? pp.lugares : null,
    });
    return ok(r);
  } catch (e) {
    console.error("stripe-webhook: falhou", e instanceof Error ? e.message.slice(0, 200) : "erro");
    return falha(500, "falhou; o Stripe volta a tentar");
  }
}
