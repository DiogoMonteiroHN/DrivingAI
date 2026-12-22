// Vendus e Moloni: pedidos e respostas, sem rede (testado em Node, usado na função `faturacao`).
// Documentação: https://www.vendus.pt/ws/ (v1.1) e https://www.moloni.pt/dev/ (v1).
import { validateNifPT } from "./fiscal.ts";

export type Programa = "vendus" | "moloni";
export type Metodo = "multibanco" | "mbway" | "cartao";
export type Iva = "normal" | "isento";
export type Opcoes = Record<string, string>;
export type Resposta = { status: number; json: unknown };
export type Pedido = { metodo: "GET" | "POST"; url: string; cabecalhos?: Record<string, string>; corpo?: string };
/** Uma compra pronta a faturar. `nif` null: consumidor final. */
export type Compra = {
  id: string; valor_cents: number; plano: "pro" | "equipa"; periodo: "mensal" | "anual"; metodo: Metodo; pago_em: string;
  cliente: { nif: string; nome: string; rua: string; codigo_postal: string; localidade: string } | null;
};
export type Item = { id: string; nome: string };

export const ID_COMPRA = /^(LM[0-9A-F]{12}|in_[A-Za-z0-9]{1,250})$/;
const TAXA_NORMAL = 23;
const ISENCAO = "M10";
const NUMERO = /^[A-Za-z0-9 ./_-]{1,60}$/;

const obj = (v: unknown): Record<string, unknown> | null => (v && typeof v === "object" && !Array.isArray(v) ? v as Record<string, unknown> : null);
const lista = (v: unknown): Record<string, unknown>[] => (Array.isArray(v) ? v.map(obj).filter((x) => x !== null) : []);
const inteiro = (v: unknown): string | null => (/^[0-9]{1,18}$/.test(String(v ?? "")) ? String(v) : null);
const texto = (v: unknown, max: number) => (typeof v === "string" ? v.replace(/[\p{Cc}\s]+/gu, " ").trim().slice(0, max) : "");
/** Valor em cêntimos; null se não for um número. */
const centimos = (v: unknown): number | null => {
  const n = typeof v === "number" ? v : typeof v === "string" && v.trim() !== "" ? Number(v) : NaN;
  return Number.isFinite(n) ? Math.round(n * 100) : null;
};
const itens = (v: unknown, id: string, nome: string): Item[] =>
  lista(v).flatMap((x) => (inteiro(x[id]) ? [{ id: inteiro(x[id])!, nome: texto(x[nome], 80) || inteiro(x[id])! }] : []));
const soDigitos = (v: unknown) => String(v ?? "").toUpperCase().replace(/^\s*PT|[\s.-]/g, "");

export const titulo = (c: Pick<Compra, "plano" | "periodo">) =>
  `LapsMate ${c.plano === "equipa" ? "Equipa" : "Pro"}, ${c.periodo === "anual" ? "1 ano" : "1 mês"}`;
const referencia = (c: Pick<Compra, "plano" | "periodo">) => `LAPSMATE-${c.plano}-${c.periodo}`.toUpperCase();
/** Dia em Lisboa (AAAA-MM-DD). */
export const diaLisboa = (ms: number) => new Intl.DateTimeFormat("sv-SE", { timeZone: "Europe/Lisbon" }).format(new Date(ms));

// ---------------------------------------------------------------------------------------
// O que se pode faturar daqui. Tudo o resto fica para emitir à mão no programa: o IVA de quem
// compra fora do continente é outro, e não se adivinha.

export type DadosCliente = { pais: unknown; codigo_postal: unknown; localidade: unknown; rua: unknown; nome: unknown; nif: unknown };

/** Verifica o cliente. `motivo`: porque é que a fatura tem de ser feita à mão. */
export function clienteDaCompra(d: DadosCliente, iva: Iva): { ok: true; cliente: Compra["cliente"] } | { ok: false; motivo: "pais" | "ilhas" | "nif" | "dados" } {
  if (d.pais !== "PT") return { ok: false, motivo: d.pais ? "pais" : "dados" };
  const cp = String(d.codigo_postal ?? "").trim();
  if (iva === "normal" && !/^[1-8][0-9]{3}(-?[0-9]{3})?$/.test(cp)) return { ok: false, motivo: /^9/.test(cp) ? "ilhas" : "dados" };
  if (d.nif === null || d.nif === undefined || d.nif === "") return { ok: true, cliente: null };
  const nif = soDigitos(d.nif);
  if (!validateNifPT(nif).ok) return { ok: false, motivo: "nif" };
  const c = { nif, nome: texto(d.nome, 160), rua: texto(d.rua, 200), codigo_postal: cp.replace(/^([0-9]{4})-?([0-9]{3})$/, "$1-$2"), localidade: texto(d.localidade, 80) };
  return c.nome && c.rua && c.localidade && /^[0-9]{4}-[0-9]{3}$/.test(c.codigo_postal) ? { ok: true, cliente: c } : { ok: false, motivo: "dados" };
}

/** A mesma pessoa e morada, sem ligar a maiúsculas, acentos, pontuação e espaços. */
const chave = (v: unknown) => String(v ?? "").normalize("NFD").replace(/[^\p{L}\p{N}]+/gu, "").toLowerCase();
const igual = (c: NonNullable<Compra["cliente"]>, f: { nome: unknown; rua: unknown; codigo_postal: unknown; localidade: unknown }) =>
  chave(f.nome) === chave(c.nome) && chave(f.rua) === chave(c.rua) && chave(f.codigo_postal) === chave(c.codigo_postal) && chave(f.localidade) === chave(c.localidade);

/** O que é um preço do Stripe: um plano nosso, um lugar extra do Equipa, ou nada nosso (null). */
export type PrecoNosso = { tipo: "plano" | "lugar"; plano: Compra["plano"]; periodo: Compra["periodo"] };
export type FaturaStripe = {
  id: string; valor_cents: number; pago_em: string; plano: Compra["plano"]; periodo: Compra["periodo"]; iva_cents: number | null;
  numero_stripe: string; cliente: DadosCliente & { email: string }; motivo: null | "moeda" | "valor" | "nif" | "misto";
};
/** Fatura do Stripe paga, com valor (nossa ou não). */
export const pagaStripe = (v: unknown): boolean => {
  const f = obj(v);
  return !!f && typeof f.id === "string" && /^in_[A-Za-z0-9]{1,250}$/.test(f.id) && f.status === "paid" && Number.isInteger(f.amount_paid) && (f.amount_paid as number) > 0;
};
/** Fatura paga do Stripe de um plano nosso; null se não é nossa (a conta pode vender outras coisas).
 *  Só se emite daqui a de um plano inteiro: com lugares extra, acertos ou dois planos, é à mão. */
export function lerFaturaStripe(v: unknown, precoDe: (preco: unknown) => PrecoNosso | null): FaturaStripe | null {
  const f = obj(v);
  if (!f || !pagaStripe(f)) return null;
  const linhas = lista(obj(f.lines)?.data);
  const nossos = linhas.map((l) => precoDe(obj(obj(l.pricing)?.price_details)?.price ?? obj(l.price)?.id));
  const plano = nossos.find((x) => x?.tipo === "plano") ?? nossos.find((x) => x);
  if (!plano) return null;
  const l = linhas[0];
  const acerto = l.proration === true || obj(obj(l.parent)?.subscription_item_details)?.proration === true;
  const simples = linhas.length === 1 && plano.tipo === "plano" && !acerto && obj(f.lines)?.has_more !== true && (l.quantity === undefined || l.quantity === null || l.quantity === 1);
  const m = obj(f.customer_address);
  const ids = lista(f.customer_tax_ids);
  const pago = obj(f.status_transitions)?.paid_at ?? f.created;
  const impostos = Array.isArray(f.total_taxes) ? lista(f.total_taxes).reduce((s, x) => s + (Number.isInteger(x.amount) ? x.amount as number : 0), 0) : Number.isInteger(f.tax) ? f.tax as number : null;
  // Um número fiscal que não seja um NIF português (ex.: VAT de outro país) trata-se à mão.
  const nif = ids.length === 0 ? null : ids.length === 1 && ids[0].type === "eu_vat" && /^PT[0-9]{9}$/.test(String(ids[0].value)) ? String(ids[0].value).slice(2) : "?";
  return {
    id: f.id as string, valor_cents: f.amount_paid as number, pago_em: new Date((typeof pago === "number" ? pago : 0) * 1000).toISOString(), plano: plano.plano, periodo: plano.periodo,
    iva_cents: impostos, numero_stripe: texto(f.number, 60),
    cliente: { pais: m?.country ?? null, codigo_postal: m?.postal_code ?? null, localidade: m?.city ?? null, rua: [texto(m?.line1, 120), texto(m?.line2, 80)].filter(Boolean).join(", "), nome: texto(f.customer_name, 160), nif, email: texto(f.customer_email, 254) },
    motivo: f.currency !== "eur" ? "moeda" : !simples ? "misto" : f.amount_paid !== f.total || (Number(f.post_payment_credit_notes_amount) || 0) > 0 ? "valor" : nif === "?" ? "nif" : null,
  };
}
/** O IVA que o Stripe cobrou contradiz o regime escolhido? Sem IVA no Stripe (o Stripe Tax pode
 *  estar desligado) não há contradição: o preço já o inclui e quem o separa é o programa. */
export function ivaContradiz(iva: Iva, valor_cents: number, iva_cents: number | null): boolean {
  if (!iva_cents) return false;
  return iva === "isento" || Math.abs(iva_cents - (valor_cents * TAXA_NORMAL) / (100 + TAXA_NORMAL)) > 1;
}
/** O pagamento desta fatura nos pagamentos do cliente no Stripe (mesmo valor, até 3 dias): inteiro e
 *  sem devolução nem disputa? Um reembolso simples não muda a fatura do Stripe. */
export function pagamentoInteiro(r: Resposta, valor_cents: number, pago_em: string): boolean | null {
  if (r.status !== 200 || !Array.isArray(obj(r.json)?.data)) return null;
  const meus = lista(obj(r.json)!.data).filter((c) => c.amount === valor_cents && c.paid === true && Math.abs(Number(c.created) * 1000 - Date.parse(pago_em)) < 3 * 86_400_000);
  return meus.length > 0 && meus.every((c) => c.amount_refunded === 0 && c.refunded !== true && c.disputed !== true);
}

// ---------------------------------------------------------------------------------------
// Leitura das respostas ao criar um documento

/** `incerta`: o programa pode ter emitido (sem resposta que se perceba). `erro`: recusou, nada saiu. */
export type Emitida = { estado: "emitida"; documento: string; numero: string; valor_cents: number | null };
export type Emissao = Emitida | { estado: "incerta" | "erro"; motivo: string };

/** Mensagem de erro do programa, curta, para o Super Admin ler. Vai no endereço da página: sem
 *  e-mails nem números compridos (contribuintes, telefones). */
export function motivoErro(r: Resposta): string {
  const partes: string[] = [];
  const andar = (v: unknown, n: number) => {
    if (partes.length >= 4 || n > 5) return;
    if (typeof v === "string") { if (v.trim()) partes.push(texto(v, 120)); return; }
    if (Array.isArray(v)) { v.slice(0, 5).forEach((x) => andar(x, n + 1)); return; }
    const o = obj(v);
    if (!o) return;
    const direto = o.message ?? o.description ?? o.error_description;
    if (typeof direto === "string") { andar(direto, n + 1); return; }
    Object.values(o).slice(0, 5).forEach((x) => andar(x, n + 1));
  };
  if (typeof r.json !== "string") andar(r.json, 0);
  const limpo = partes.join("; ").replace(/\S+@\S+/g, "…").replace(/\d(?:[\s.-]?\d){8,}/g, "…");
  return `${r.status}${limpo ? `: ${limpo}` : ""}`.slice(0, 280);
}

// ---------------------------------------------------------------------------------------
// Vendus: chave da API por Basic auth; tem modo de testes ("tests").
const VENDUS = "https://www.vendus.pt/ws/v1.1";
export const vendus = {
  pedido(chave: string, caminho: string, corpo?: unknown): Pedido {
    return {
      metodo: corpo ? "POST" : "GET", url: `${VENDUS}${caminho}`,
      cabecalhos: { Authorization: `Bearer ${chave}`, ...(corpo ? { "Content-Type": "application/json" } : {}) },
      ...(corpo ? { corpo: JSON.stringify(corpo) } : {}),
    };
  },
  nif: (r: Resposta): string | null => (r.status === 200 ? soDigitos(obj(r.json)?.fiscal_id) || null : null),
  listas(caixas: Resposta, pagamentos: Resposta): Record<string, Item[]> {
    const p = itens(pagamentos.json, "id", "title");
    return { caixa: itens(caixas.json, "id", "title"), pag_multibanco: p, pag_mbway: p, pag_cartao: p };
  },
  clientes: (chave: string, nif: string) => vendus.pedido(chave, `/clients/?${new URLSearchParams({ fiscal_id: nif, per_page: "10" })}`),
  /** Fichas com este NIF: "nova" (não há), "igual" (uma, com os mesmos dados), "outra" (dados diferentes ou várias); null sem resposta. */
  lerClientes(r: Resposta, c: NonNullable<Compra["cliente"]>): "nova" | "igual" | "outra" | null {
    if (r.status === 404) return "nova";
    if (r.status !== 200 || !Array.isArray(r.json)) return null;
    const x = lista(r.json).filter((f) => soDigitos(f.fiscal_id) === c.nif);
    if (x.length === 0) return r.json.length ? null : "nova";
    return x.length === 1 && igual(c, { nome: x[0].name, rua: x[0].address, codigo_postal: x[0].postalcode, localidade: x[0].city }) ? "igual" : "outra";
  },
  procurar: (chave: string, id: string, testes: boolean) =>
    vendus.pedido(chave, `/documents/?${new URLSearchParams({ external_reference: id, type: "FR", mode: testes ? "tests" : "normal", per_page: "10" })}`),
  criar(chave: string, c: Compra, o: Opcoes, iva: Iva, testes: boolean): Pedido {
    const valor = (c.valor_cents / 100).toFixed(2);
    return vendus.pedido(chave, "/documents/", {
      register_id: Number(o.caixa), type: "FR", mode: testes ? "tests" : "normal", external_reference: c.id, tx_id: c.id, errors_full: "yes",
      // Sem NIF não se manda cliente: sai a consumidor final (é o que a documentação pede).
      ...(c.cliente ? { client: { fiscal_id: c.cliente.nif, name: c.cliente.nome, address: c.cliente.rua, postalcode: c.cliente.codigo_postal, city: c.cliente.localidade, country: "PT", send_email: "no" } } : {}),
      items: [{ reference: referencia(c), title: titulo(c), qty: 1, gross_price: valor, type_id: "S", stock_control: 0, ...(iva === "normal" ? { tax_id: "NOR" } : { tax_id: "ISE", tax_exemption: ISENCAO }) }],
      payments: [{ id: Number(o[`pag_${c.metodo}`]), amount: valor }],
    });
  },
  lerDocumento(v: unknown): Emitida | null {
    const d = obj(v);
    const documento = inteiro(d?.id);
    const numero = texto(d?.number, 80);
    return documento && NUMERO.test(numero) ? { estado: "emitida", documento, numero, valor_cents: centimos(d?.amount_gross) } : null;
  },
  /** Documentos com a nossa referência (e se estão em vigor). null se a procura não respondeu como
   *  devia: basta um documento de outra compra para saber que o filtro não foi aplicado. */
  lerProcura(r: Resposta, id: string): { doc: Emitida; valido: boolean }[] | null {
    if (r.status === 404) return [];
    if (r.status !== 200 || !Array.isArray(r.json)) return null;
    const fora: { doc: Emitida; valido: boolean }[] = [];
    for (const x of r.json) {
      const d = obj(x);
      const doc = d?.external_reference === id ? vendus.lerDocumento(d) : null;
      if (!doc) return null;
      fora.push({ doc, valido: d!.status === "N" || d!.status === undefined });
    }
    return fora;
  },
  lerCriado(r: Resposta): Emissao {
    if (r.status === 200 || r.status === 201) return vendus.lerDocumento(r.json) ?? { estado: "incerta", motivo: "resposta sem número" };
    // 4xx: recusou. Menos o 408 e o 409, que não dizem se ficou feito.
    if (r.status >= 400 && r.status < 500 && r.status !== 408 && r.status !== 409) return { estado: "erro", motivo: motivoErro(r) };
    return { estado: "incerta", motivo: motivoErro(r) };
  },
};

// ---------------------------------------------------------------------------------------
// Moloni: sessão OAuth (1 h, renovável durante 14 dias). A fatura cria-se em rascunho, confirma-se
// o total e só depois se fecha.
const MOLONI = "https://api.moloni.pt/v1";
export type Tokens = { access: string; refresh: string; ate: number; renovar_ate: number };
/** Campos aninhados como a API aceita por defeito: products[0][name]=… */
export function formularioAninhado(dados: Record<string, unknown>): string {
  const u = new URLSearchParams();
  const por = (k: string, v: unknown) => {
    if (v === undefined || v === null) return;
    if (Array.isArray(v)) v.forEach((x, i) => por(`${k}[${i}]`, x));
    else if (typeof v === "object") for (const [a, b] of Object.entries(v)) por(`${k}[${a}]`, b);
    else u.append(k, String(v));
  };
  for (const [k, v] of Object.entries(dados)) por(k, v);
  return u.toString();
}
const TOKEN = /^[A-Za-z0-9_.-]{10,200}$/;
export const mesmoNome = (a: string, b: string) => chave(a) === chave(b);
export const moloni = {
  enderecoLigar: (id: string, volta: string) =>
    `https://www.moloni.pt/ac/root/oauth/?${new URLSearchParams({ response_type: "code", client_id: id, redirect_uri: volta })}`,
  grant: (dados: Record<string, string>): Pedido => ({ metodo: "GET", url: `${MOLONI}/grant/?${new URLSearchParams(dados)}` }),
  lerTokens(r: Resposta, agora: number): Tokens | null {
    const j = r.status === 200 ? obj(r.json) : null;
    const segundos = Number(j?.expires_in);
    if (typeof j?.access_token !== "string" || !TOKEN.test(j.access_token) || typeof j.refresh_token !== "string" || !TOKEN.test(j.refresh_token)) return null;
    // 1 min de folga na hora de validade; 14 dias para renovar.
    return { access: j.access_token, refresh: j.refresh_token, ate: agora + (Number.isFinite(segundos) && segundos > 60 ? segundos - 60 : 60) * 1000, renovar_ate: agora + 14 * 86_400_000 };
  },
  pedido: (token: string, caminho: string, dados: Record<string, unknown>): Pedido => ({
    metodo: "POST", url: `${MOLONI}/${caminho}/?${new URLSearchParams({ access_token: token, human_errors: "true" })}`,
    cabecalhos: { "Content-Type": "application/x-www-form-urlencoded" }, corpo: formularioAninhado(dados),
  }),
  /** As empresas da conta com o nosso NIF. */
  empresas: (r: Resposta, nif: string): Item[] => itens(lista(r.json).filter((x) => soDigitos(x.vat) === nif), "company_id", "name"),
  listas(r: { series: Resposta; impostos: Resposta; unidades: Resposta; prazos: Resposta; pagamentos: Resposta }): Record<string, Item[]> {
    const p = itens(r.pagamentos.json, "payment_method_id", "name");
    return {
      // O nome da série faz parte do número da fatura: só as que se conseguem gravar.
      serie: itens(lista(r.series.json).filter((x) => /^[A-Za-z0-9 ./_-]{1,30}$/.test(texto(x.name, 80))), "document_set_id", "name"),
      // Só o IVA a 23 %: os outros não servem para o que se vende aqui.
      imposto: itens(lista(r.impostos.json).filter((x) => moloni.eIvaNormal(x)), "tax_id", "name"),
      unidade: itens(r.unidades.json, "unit_id", "name"), prazo: itens(r.prazos.json, "maturity_date_id", "name"),
      pag_multibanco: p, pag_mbway: p, pag_cartao: p,
    };
  },
  eIvaNormal: (x: Record<string, unknown>) => Number(x.value) === TAXA_NORMAL && Number(x.saft_type) === 1 && (x.fiscal_zone === undefined || x.fiscal_zone === "PT"),
  documento(c: Compra, o: Opcoes, iva: Iva, ids: { cliente: string; artigo: string }, agora: number): Record<string, unknown> {
    const hoje = diaLisboa(agora);
    return {
      company_id: o.empresa, date: hoje, expiration_date: hoje, document_set_id: o.serie, customer_id: ids.cliente, our_reference: c.id,
      products: [{
        product_id: ids.artigo, name: titulo(c), qty: 1, order: 1,
        // Preço sem IVA; o total confere-se antes de fechar.
        price: iva === "normal" ? Number((c.valor_cents / (100 + TAXA_NORMAL)).toFixed(6)) : c.valor_cents / 100,
        ...(iva === "normal" ? { taxes: [{ tax_id: o.imposto, value: TAXA_NORMAL, order: 1, cumulative: 0 }] } : { exemption_reason: ISENCAO }),
      }],
      payments: [{ payment_method_id: o[`pag_${c.metodo}`], date: `${diaLisboa(Date.parse(c.pago_em))} 00:00:00`, value: (c.valor_cents / 100).toFixed(2) }],
    };
  },
  /** A nossa ficha de consumidor final (há quem use o 999999990 em fichas com nome de pessoas). */
  FINAL: { numero: "LAPSMATE-CF", nome: "Consumidor final" },
  /** Fichas com o NIF certo: a que serve, "nova" (criar) ou "outra" (não se escolhe por ninguém). */
  ficha(fichas: Record<string, unknown>[], c: Compra): { id: string } | "nova" | "outra" {
    const cl = c.cliente;
    const x = cl ? fichas : fichas.filter((f) => f.number === moloni.FINAL.numero);
    if (x.length === 0) return "nova";
    const serve = x.length === 1 && (cl ? igual(cl, { nome: x[0].name, rua: x[0].address, codigo_postal: x[0].zip_code, localidade: x[0].city }) : x[0].name === moloni.FINAL.nome);
    const id = inteiro(x[0].customer_id);
    return serve && id ? { id } : "outra";
  },
  cliente(c: Compra, o: Opcoes, numero: string): Record<string, unknown> {
    const x = c.cliente;
    return {
      company_id: o.empresa, vat: x?.nif ?? "999999990", number: numero, name: x?.nome ?? moloni.FINAL.nome, language_id: 1, country_id: 1,
      address: x?.rua ?? "Desconhecida", zip_code: x?.codigo_postal, city: x?.localidade ?? "Desconhecida", maturity_date_id: o.prazo, payment_method_id: o[`pag_${c.metodo}`],
    };
  },
  artigo: (c: Compra, o: Opcoes, iva: Iva, categoria: string): Record<string, unknown> => ({
    company_id: o.empresa, category_id: categoria, type: 2, name: titulo(c), reference: referencia(c), unit_id: o.unidade, has_stock: 0, stock: 0,
    price: iva === "normal" ? Number((c.valor_cents / (100 + TAXA_NORMAL)).toFixed(6)) : c.valor_cents / 100,
    ...(iva === "normal" ? { taxes: [{ tax_id: o.imposto, value: TAXA_NORMAL, order: 1, cumulative: 0 }] } : { exemption_reason: ISENCAO }),
  }),
  referencia,
  /** Id de uma criação que correu bem ({valid: 1, <campo>: id}); null se recusou. */
  criado: (r: Resposta, campo: string): string | null => (moloni.valido(r) ? inteiro(obj(r.json)?.[campo]) : null),
  valido: (r: Resposta): boolean => r.status === 200 && Number(obj(r.json)?.valid) === 1,
  lerDocumento(r: Resposta, id: string): { fechado: boolean; rascunho: boolean; valor_cents: number | null; numero: string | null; referencia: string; nif: string; nome: string } | null {
    const d = r.status === 200 ? obj(r.json) : null;
    if (!d || inteiro(d.document_id) !== id) return null;
    const serie = texto(obj(d.document_set)?.name, 30);
    const numero = `FR ${serie}/${inteiro(d.number) ?? ""}`;
    const temNumero = !!serie && !!inteiro(d.number) && Number(d.number) > 0 && NUMERO.test(numero);
    return {
      fechado: Number(d.status) === 1, rascunho: d.status !== undefined && d.status !== null && Number(d.status) === 0,
      valor_cents: centimos(d.net_value), numero: temNumero ? numero : null, referencia: texto(d.our_reference, 60), nif: soDigitos(d.entity_vat), nome: texto(d.entity_name, 200),
    };
  },
};
