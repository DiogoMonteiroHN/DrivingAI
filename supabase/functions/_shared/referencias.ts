// Multibanco e MB WAY pelo ifthenpay e pelo Eupago: pedidos e respostas, sem rede (testado).
// Fontes (lidas a 22/12/2026): https://ifthenpay.com/docs/en/ (OpenAPI de multibanco v1.0, mbway
// v2.0 e callback v1.0) e https://docs.eupago.pt/ (Multibanco, MB WAY v1.02, Reference
// Information, API Response Codes). O aviso de pagamento deles nunca é prova: pergunta-se
// sempre ao fornecedor se o pedido foi pago (consulta + estadoDaConsulta).

export type Fornecedor = "ifthenpay" | "eupago";
export type Metodo = "multibanco" | "mbway";
export type Modo = "teste" | "real";
export type Chaves = { backoffice?: string; multibanco?: string; mbway?: string; aviso?: string; api?: string };
export type Pedido = { url: string; metodo: "GET" | "POST"; cabecalhos?: Record<string, string>; corpo?: Record<string, unknown> };
export type Resposta = { status: number; json: unknown };

export type Ordem = {
  id: string;
  fornecedor: Fornecedor;
  metodo: Metodo;
  modo: Modo;
  valor_cents: number;
  entidade?: string | null;
  referencia?: string | null;
  pedido_id?: string | null;
  criado_em?: string;
};
export type Emitida = { entidade: string | null; referencia: string | null; pedido_id: string | null; expira_em: string };
export type EstadoConsulta = "pago" | "pendente" | "expirado" | "recusado" | "erro";

/** Dias para pagar uma referência Multibanco (até às 23:59 desse dia, hora de Lisboa). */
export const DIAS_MULTIBANCO = 3;
export const ID_ORDEM = /^LM[0-9A-F]{12}$/;
const IF = "https://api.ifthenpay.com";
const EU = { teste: "https://sandbox.eupago.pt", real: "https://clientes.eupago.pt" };

const obj = (v: unknown): Record<string, unknown> => (v && typeof v === "object" && !Array.isArray(v) ? v as Record<string, unknown> : {});
const txt = (v: unknown): string | null => (typeof v === "string" ? v.trim() : typeof v === "number" && Number.isFinite(v) ? String(v) : null);
export const euros = (cents: number): string => `${Math.floor(cents / 100)}.${String(cents % 100).padStart(2, "0")}`;
/** "14.99" / "14.99000" / 14.99 → 1499; null se não é um valor certo em cêntimos. */
export function cents(v: unknown): number | null {
  const t = txt(v);
  const m = t === null ? null : /^(\d{1,8})(?:\.(\d{1,8}))?$/.exec(t);
  if (!m) return null;
  const dec = (m[2] ?? "").padEnd(2, "0");
  if (/[1-9]/.test(dec.slice(2))) return null;
  return Number(m[1]) * 100 + Number(dec.slice(0, 2));
}

/** Telemóvel português (MB WAY): 9 algarismos a começar por 9, com ou sem +351 e espaços. */
export function telemovel(v: unknown): string | null {
  if (typeof v !== "string" || v.length > 30) return null;
  const m = /^(?:\+351|00351|351)?(9[1236]\d{7})$/.exec(v.replace(/[\s.()-]/g, ""));
  return m ? m[1] : null;
}

/** Data (AAAA-MM-DD) em Lisboa, `dias` depois de `agora`. */
export function diaLisboa(agora: number, dias: number): string {
  const hoje = new Intl.DateTimeFormat("en-CA", { timeZone: "Europe/Lisbon", year: "numeric", month: "2-digit", day: "2-digit" }).format(new Date(agora));
  const d = new Date(`${hoje}T12:00:00Z`);
  d.setUTCDate(d.getUTCDate() + dias);
  return d.toISOString().slice(0, 10);
}
/** O fim (23:59:59) de um dia em Lisboa, em UTC. */
export function fimDoDiaLisboa(dia: string): string {
  const t = Date.parse(`${dia}T23:59:59Z`);
  const hora = Number(new Intl.DateTimeFormat("en-GB", { timeZone: "Europe/Lisbon", hour: "2-digit", hourCycle: "h23" }).format(new Date(t)));
  return new Date(t - (hora === 0 ? 3_600_000 : 0)).toISOString();
}

/** O pedido que cria o pagamento. null se falta a chave (ou o método não existe nesse modo). */
export function pedidoCriar(o: Ordem, k: Chaves, telefone: string | null, agora: number): Pedido | null {
  if (o.metodo === "mbway" && !telefone) return null;
  const descricao = `LapsMate ${o.id}`;
  if (o.fornecedor === "ifthenpay") {
    if (o.metodo === "multibanco") {
      if (!k.multibanco) return null;
      return {
        url: `${IF}/multibanco/reference/${o.modo === "real" ? "init" : "sandbox"}`, metodo: "POST",
        corpo: { mbKey: k.multibanco, orderId: o.id, amount: euros(o.valor_cents), description: descricao, expiryDays: DIAS_MULTIBANCO },
      };
    }
    // O MB WAY do ifthenpay não tem sandbox: em teste nunca se chama o de produção.
    if (!k.mbway || o.modo !== "real") return null;
    return {
      url: `${IF}/spg/payment/mbway`, metodo: "POST",
      corpo: { mbWayKey: k.mbway, orderId: o.id, amount: euros(o.valor_cents), mobileNumber: `351#${telefone}`, description: descricao },
    };
  }
  if (!k.api) return null;
  if (o.metodo === "multibanco") {
    return {
      url: `${EU[o.modo]}/clientes/rest_api/multibanco/create`, metodo: "POST",
      corpo: { chave: k.api, valor: Number(euros(o.valor_cents)), id: o.id, data_fim: diaLisboa(agora, DIAS_MULTIBANCO), per_dup: 0 },
    };
  }
  return {
    url: `${EU[o.modo]}/api/v1.02/mbway/create`, metodo: "POST", cabecalhos: { Authorization: `ApiKey ${k.api}` },
    corpo: {
      payment: { identifier: o.id, amount: { value: Number(euros(o.valor_cents)), currency: "EUR" }, customerPhone: telefone, countryCode: "+351" },
      customer: { notify: false },
    },
  };
}

const ENT = /^\d{5}$/;
const REF = /^\d{1,15}$/;
const PED = /^[A-Za-z0-9_-]{1,100}$/;

/** Lê a resposta do pedido. `codigo`: o que o fornecedor disse (para os registos). */
export function lerCriado(o: Ordem, r: Resposta, agora: number): { ok: true; emitida: Emitida } | { ok: false; codigo: string } {
  const j = obj(r.json);
  const mau = (c: unknown) => ({ ok: false as const, codigo: `${r.status} ${(txt(c) ?? "-").slice(0, 80)}` });
  const fimMb = fimDoDiaLisboa(diaLisboa(agora, DIAS_MULTIBANCO));
  // Os 5 min do Eupago; os 4 do ifthenpay.
  const fimMbway = (min: number) => new Date(agora + min * 60_000).toISOString();
  if (o.fornecedor === "ifthenpay") {
    const ped = txt(j.RequestId);
    if (r.status !== 200 || !ped || !PED.test(ped)) return mau(j.Message ?? j.Status);
    if (o.metodo === "mbway") {
      return txt(j.Status) === "000" ? { ok: true, emitida: { entidade: null, referencia: null, pedido_id: ped, expira_em: fimMbway(4) } } : mau(j.Status);
    }
    const [e, f] = [txt(j.Entity), txt(j.Reference)?.replace(/\s/g, "") ?? null];
    if (txt(j.Status) !== "0" || !e || !f || !ENT.test(e) || !REF.test(f) || txt(j.OrderId) !== o.id || cents(j.Amount) !== o.valor_cents) {
      return mau(j.Message ?? j.Status);
    }
    return { ok: true, emitida: { entidade: e, referencia: f, pedido_id: ped, expira_em: fimMb } };
  }
  if (o.metodo === "multibanco") {
    const [e, f] = [txt(j.entidade), txt(j.referencia)?.replace(/\s/g, "") ?? null];
    if (r.status !== 200 || j.sucesso !== true || !e || !f || !ENT.test(e) || !REF.test(f) || cents(j.valor) !== o.valor_cents) return mau(j.resposta ?? j.estado);
    return { ok: true, emitida: { entidade: e, referencia: f, pedido_id: null, expira_em: fimMb } };
  }
  const f = txt(j.reference);
  const t = txt(j.transactionID);
  if ((r.status !== 201 && r.status !== 200) || j.transactionStatus !== "Success" || !f || !REF.test(f)) return mau(j.code ?? j.transactionStatus);
  return { ok: true, emitida: { entidade: null, referencia: f, pedido_id: t && PED.test(t) ? t : null, expira_em: fimMbway(5) } };
}

/** A pergunta "este pedido foi pago?". null se não há como perguntar (sandbox do ifthenpay). */
export function pedidoConsulta(o: Ordem, k: Chaves): Pedido | null {
  if (o.fornecedor === "ifthenpay") {
    if (o.modo !== "real" || !o.pedido_id) return null;
    if (o.metodo === "mbway") {
      return k.mbway
        ? { url: `${IF}/spg/payment/mbway/status?${new URLSearchParams({ mbWayKey: k.mbway, requestId: o.pedido_id })}`, metodo: "GET" }
        : null;
    }
    if (!k.multibanco || !o.criado_em) return null;
    // Um dia de folga para cada lado: as datas deles são de Lisboa.
    const t = Date.parse(o.criado_em);
    return {
      url: `${IF}/multibanco/reference/list`, metodo: "POST",
      corpo: { mbKey: k.multibanco, fromDate: diaLisboa(t, -1), toDate: diaLisboa(t, 1), orderId: o.id },
    };
  }
  if (!k.api || !o.referencia) return null;
  return {
    url: `${EU[o.modo]}/clientes/rest_api/multibanco/info`, metodo: "POST",
    corpo: { chave: k.api, referencia: o.referencia, ...(o.entidade ? { entidade: o.entidade } : {}) },
  };
}

/** Aviso do ifthenpay (já com a chave confirmada). */
export function avisoIfthenpay(query: URLSearchParams): Aviso | null {
  const id = query.get("orderId");
  const ped = query.get("requestId");
  return id && ID_ORDEM.test(id) ? { id, referencia: null, pedido_id: ped && PED.test(ped) ? ped : null, reembolso: false } : null;
}

/** Só é "pago" se a resposta for deste pedido (número, referência e, quando vem, valor). */
export function estadoDaConsulta(o: Ordem, r: Resposta): EstadoConsulta {
  if (r.status !== 200) return "erro";
  if (o.fornecedor === "ifthenpay" && o.metodo === "multibanco") {
    if (!Array.isArray(r.json)) return "erro";
    const x = r.json.map(obj).find((l) => txt(l.requestId) === o.pedido_id && txt(l.orderId) === o.id);
    // Uma referência nossa tem de lá estar: sem ela, a resposta não serve (ex.: outra MB KEY).
    if (!x) return "erro";
    if (cents(x.amount) !== o.valor_cents || txt(x.reference)?.replace(/\s/g, "") !== o.referencia) return "erro";
    return txt(x.status) === "PAID" ? "pago" : "pendente";
  }
  const j = obj(r.json);
  if (o.fornecedor === "ifthenpay") {
    if (txt(j.RequestId) !== o.pedido_id) return "erro";
    const s = txt(j.Status);
    // Ao criar, "000" quer dizer "à espera"; na consulta, "pago". A documentação não diz o que a
    // consulta devolve enquanto o piloto não aceita: uma mensagem de espera nunca conta como pago.
    if (s === "000" && /pend|wait|aguard|espera|initiali/i.test(txt(j.Message) ?? "")) return "pendente";
    return s === "000" ? "pago" : s === "101" ? "expirado" : s === "020" || s === "122" ? "recusado" : "pendente";
  }
  if (j.sucesso !== true) return "erro";
  const semZeros = (v: string | null | undefined) => (v ?? "").replace(/\s/g, "").replace(/^0+/, "");
  if (semZeros(txt(j.referencia)) !== semZeros(o.referencia) || txt(j.identificador) !== o.id) return "erro";
  switch (txt(j.estado)?.toLowerCase()) {
    // "transferida": contas antigas, já pago e transferido para nós.
    case "paga": case "transferida": return "pago";
    case "expirada": return "expirado";
    case "cancelada": case "erro": case "devolvida": case "reembolsada": return "recusado";
    default: return "pendente";
  }
}

/** Segunda pergunta do Multibanco do ifthenpay: a lista dos pagamentos concluídos (a que o
 *  backoffice deles mostra; "List of Payments" v1.0). A lista de referências pode ainda não dizer
 *  PAID quando o pagamento já lá está. null se não se aplica ou falta a chave de backoffice. */
export function pedidoPagamentos(o: Ordem, k: Chaves): Pedido | null {
  if (o.fornecedor !== "ifthenpay" || o.metodo !== "multibanco" || o.modo !== "real" || !o.referencia || !k.backoffice) return null;
  return { url: `${IF}/v2/payments/read`, metodo: "POST", corpo: { boKey: k.backoffice, orderId: o.id } };
}

/** Só é "pago" com o nosso número, a nossa referência e o valor certo no mesmo pagamento.
 *  Sem isso é "pendente" (a lista só tem pagamentos concluídos); "erro" se não se percebe. */
export function estadoDosPagamentos(o: Ordem, r: Resposta): EstadoConsulta {
  const j = obj(r.json);
  if (r.status !== 200 || txt(j.status) !== "200" || !Array.isArray(j.payments)) return "erro";
  const meus = j.payments.map(obj).filter((l) => txt(l.orderId) === o.id);
  if (meus.length === 0) return "pendente";
  const semZeros = (v: string | null | undefined) => (v ?? "").replace(/\s/g, "").replace(/^0+/, "");
  return meus.some((l) => cents(l.amount) === o.valor_cents && semZeros(txt(l.reference)) !== "" && semZeros(txt(l.reference)) === semZeros(o.referencia))
    ? "pago" : "erro";
}

/** Ativar o aviso de pagamento do ifthenpay, um pedido por chave. */
export function pedidosAtivarAviso(k: Chaves, base: string): Pedido[] {
  if (!k.backoffice || !k.aviso) return [];
  const urlCb = `${base}/aviso/ifthenpay?key=[ANTI_PHISHING_KEY]&orderId=[ORDER_ID]&requestId=[REQUEST_ID]`;
  return ([["MB", k.multibanco], ["MBWAY", k.mbway]] as const).flatMap(([paymentMethod, paymentKey]) => paymentKey
    ? [{ url: `${IF}/v2/callback/activation`, metodo: "POST" as const, corpo: { boKey: k.backoffice, paymentMethod, paymentKey, apKey: k.aviso, urlCb } }]
    : []);
}

export type Aviso = { id: string; referencia: string | null; pedido_id: string | null; reembolso: boolean };
/** O que diz um aviso do Eupago: GET (webhook 1.0) ou POST sem cifra (2.0). Nada disto é prova:
 *  a referência só serve para perguntar por ela, e a resposta tem de trazer o nosso número. */
export function avisoEupago(query: URLSearchParams, corpo: unknown): Aviso | null {
  const c = obj(corpo);
  const lista = Array.isArray(c.transactions) ? c.transactions : [c.transactions ?? c.transaction];
  const t = obj(lista[0]);
  const id = query.get("identificador") ?? txt(t.identifier);
  const ref = query.get("referencia") ?? txt(t.reference);
  if (!id || !ID_ORDEM.test(id)) return null;
  return { id, referencia: ref && REF.test(ref) ? ref : null, pedido_id: null, reembolso: /^refund/i.test(txt(t.status) ?? "") };
}
