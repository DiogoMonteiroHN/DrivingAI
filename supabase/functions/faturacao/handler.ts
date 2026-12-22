// Faturas no Vendus ou no Moloni, só por ordem de um Super Admin com 2FA e uma compra de cada vez.
// Um documento fiscal não se apaga: antes de pedir reserva-se a compra na base de dados, e se já
// houve uma tentativa sem resposta procura-se primeiro no programa pela nossa referência.
import {
  clienteDaCompra, type Compra, type Emissao, type FaturaStripe, ID_COMPRA, type Item, type Iva, lerFaturaStripe, type Metodo, moloni, motivoErro, type Opcoes,
  type Pedido, type Programa, type Resposta, type Tokens, vendus,
} from "../_shared/faturacao.ts";

export type Config = {
  programa: Programa; ligado: boolean; iva: Iva | null; opcoes: Opcoes; verificado: boolean; nif: string | null;
  credenciais: { api?: string; id?: string; segredo?: string; tokens?: string };
};
export type CompraRef = {
  id: string; valor_cents: number; plano: "pro" | "equipa"; periodo: "mensal" | "anual"; metodo: Metodo; pago_em: string; conta: boolean;
  pais: string | null; codigo_postal: string | null; localidade: string | null; rua: string | null; nif: string | null; nome: string | null;
};
export interface Deps {
  agora(): number;
  eSuperAdmin(): Promise<boolean>;
  /** Endereço do site para onde o Moloni volta depois da entrada. */
  volta: string | null;
  /** O programa pedido ou, sem nome, o que está ligado. */
  config(p?: Programa): Promise<Config | null>;
  guardarTokens(t: Tokens): Promise<void>;
  marcar(p: Programa, nosso: boolean): Promise<void>;
  compra(id: string): Promise<CompraRef | null>;
  reservar(id: string, p: Programa, valor: number): Promise<string>;
  fechar(id: string, admin: string, e: { estado: "emitida" | "incerta" | "erro"; documento?: string; numero?: string; motivo?: string }): Promise<boolean>;
  estados(ids: string[]): Promise<Record<string, { estado: string; numero: string | null; erro: string | null; programa: string }>>;
  /** GET ao Stripe (null: sem chave real). */
  stripe: ((caminho: string) => Promise<Resposta>) | null;
  planoDe(): Promise<(preco: unknown) => { plano: "pro" | "equipa"; periodo: "mensal" | "anual" } | null>;
  pedir(p: Pedido): Promise<Resposta>;
}
export type Saida = { status: number; corpo: Record<string, unknown> };
const r = (status: number, corpo: Record<string, unknown>): Saida => ({ status, corpo });
/** Falha que se explica ao Super Admin. */
class Falha extends Error {
  codigo: string;
  motivo: string;
  constructor(codigo: string, motivo = "") {
    super(codigo);
    this.codigo = codigo;
    this.motivo = motivo;
  }
}
const PROGRAMA = (v: unknown): Programa | null => (v === "vendus" || v === "moloni" ? v : null);

export async function handle(user: { id: string } | null, body: unknown, deps: Deps): Promise<Saida> {
  if (!user) return r(401, { ok: false, erro: "sessao" });
  const b = body && typeof body === "object" ? body as Record<string, unknown> : {};
  if (!(await deps.eSuperAdmin())) return r(403, { ok: false, erro: "admin" });
  try {
    const p = PROGRAMA(b.programa);
    switch (b.acao) {
      case "verificar": return p ? await verificar(p, deps) : r(400, { ok: false, erro: "pedido" });
      case "ensaiar": return p ? await ensaiar(p, deps) : r(400, { ok: false, erro: "pedido" });
      case "moloni_ligar": return await moloniLigar(deps);
      case "moloni_codigo": return await moloniCodigo(b.codigo, deps);
      case "cartao": return await listaCartao(deps);
      case "emitir": return typeof b.id === "string" && ID_COMPRA.test(b.id) ? await emitir(b.id, user.id, deps) : r(400, { ok: false, erro: "pedido" });
      default: return r(400, { ok: false, erro: "pedido" });
    }
  } catch (e) {
    if (e instanceof Falha) return r(409, { ok: false, erro: e.codigo, ...(e.motivo ? { motivo: e.motivo } : {}) });
    throw e;
  }
}

// ---------------------------------------------------------------------------------------
// Ligação aos programas

async function lerConfig(p: Programa, deps: Deps): Promise<Config> {
  const c = await deps.config(p);
  if (!c) throw new Falha("pedido");
  if (!c.nif) throw new Falha("nif_empresa");
  if (p === "vendus" ? !c.credenciais.api : !c.credenciais.id || !c.credenciais.segredo) throw new Falha("credenciais");
  return c;
}

/** Um token do Moloni que ainda sirva (renova a sessão se for preciso). */
async function tokenMoloni(c: Config, deps: Deps): Promise<string> {
  let t: Tokens | null = null;
  try { t = c.credenciais.tokens ? JSON.parse(c.credenciais.tokens) as Tokens : null; } catch { /* sessão estragada: liga-se outra vez */ }
  if (!t || typeof t.access !== "string" || t.renovar_ate <= deps.agora()) throw new Falha("ligar_moloni");
  if (t.ate > deps.agora() + 60_000) return t.access;
  const novo = moloni.lerTokens(await deps.pedir(moloni.grant({ grant_type: "refresh_token", client_id: c.credenciais.id!, client_secret: c.credenciais.segredo!, refresh_token: t.refresh })), deps.agora());
  if (!novo) throw new Falha("ligar_moloni");
  await deps.guardarTokens(novo);
  return novo.access;
}

async function moloniLigar(deps: Deps): Promise<Saida> {
  const c = await lerConfig("moloni", deps);
  if (!deps.volta) throw new Falha("site");
  return r(200, { ok: true, url: moloni.enderecoLigar(c.credenciais.id!, deps.volta) });
}

async function moloniCodigo(codigo: unknown, deps: Deps): Promise<Saida> {
  if (typeof codigo !== "string" || !/^[A-Za-z0-9_.-]{5,200}$/.test(codigo)) return r(400, { ok: false, erro: "pedido" });
  const c = await lerConfig("moloni", deps);
  if (!deps.volta) throw new Falha("site");
  const t = moloni.lerTokens(await deps.pedir(moloni.grant({
    grant_type: "authorization_code", client_id: c.credenciais.id!, client_secret: c.credenciais.segredo!, redirect_uri: deps.volta, code: codigo,
  })), deps.agora());
  if (!t) throw new Falha("ligar_moloni");
  await deps.guardarTokens(t);
  return r(200, { ok: true });
}

/** Confirma que a conta é a da empresa e devolve as listas para escolher. */
async function verificar(p: Programa, deps: Deps): Promise<Saida> {
  const c = await lerConfig(p, deps);
  let listas: Record<string, Item[]>;
  let nosso: boolean;
  if (p === "vendus") {
    const chave = c.credenciais.api!;
    const conta = await deps.pedir(vendus.pedido(chave, "/account/"));
    const nif = vendus.nif(conta);
    if (!nif) throw new Falha("programa", motivoErro(conta));
    nosso = nif === c.nif;
    if (nosso) {
      const [caixas, pag] = await Promise.all([deps.pedir(vendus.pedido(chave, "/registers/?per_page=100")), deps.pedir(vendus.pedido(chave, "/documents/paymentmethods/?per_page=100"))]);
      if (caixas.status !== 200 || pag.status !== 200) throw new Falha("programa", motivoErro(caixas.status !== 200 ? caixas : pag));
      listas = vendus.listas(caixas, pag);
    }
  } else {
    const token = await tokenMoloni(c, deps);
    const res = await deps.pedir(moloni.pedido(token, "companies/getAll", {}));
    if (res.status !== 200 || !Array.isArray(res.json)) throw new Falha("programa", motivoErro(res));
    const empresas = moloni.empresas(res, c.nif!);
    nosso = empresas.length > 0;
    if (nosso) {
      const escolhida = empresas.find((x) => x.id === c.opcoes.empresa) ?? (empresas.length === 1 ? empresas[0] : null);
      listas = { empresa: empresas };
      if (escolhida) {
        const ler = (caminho: string) => deps.pedir(moloni.pedido(token, caminho, { company_id: escolhida.id }));
        const [series, impostos, unidades, prazos, pagamentos] = await Promise.all(["documentSets/getAll", "taxes/getAll", "measurementUnits/getAll", "maturityDates/getAll", "paymentMethods/getAll"].map(ler));
        const mau = [series, impostos, unidades, prazos, pagamentos].find((x) => x.status !== 200 || !Array.isArray(x.json));
        if (mau) throw new Falha("programa", motivoErro(mau));
        listas = { empresa: empresas, ...moloni.listas({ series, impostos, unidades, prazos, pagamentos }) };
      }
    }
  }
  await deps.marcar(p, nosso);
  if (!nosso) throw new Falha("outro_nif");
  return r(200, { ok: true, listas: listas! });
}

const PRECISA: Record<Programa, string[]> = { vendus: ["caixa"], moloni: ["empresa", "serie", "unidade", "prazo"] };
function completo(c: Config): Iva {
  const precisa = [...PRECISA[c.programa], "pag_multibanco", "pag_mbway", "pag_cartao", ...(c.programa === "moloni" && c.iva === "normal" ? ["imposto"] : [])];
  if (!c.iva || !c.verificado || precisa.some((k) => !/^[0-9]{1,18}$/.test(c.opcoes[k] ?? ""))) throw new Falha("escolhas");
  return c.iva;
}

/** Ensaio sem valor fiscal: no Vendus, um documento do modo de testes; no Moloni, um rascunho que se apaga. */
async function ensaiar(p: Programa, deps: Deps): Promise<Saida> {
  const c = await lerConfig(p, deps);
  const iva = completo(c);
  const compra: Compra = {
    id: `ENSAIO${deps.agora()}`, valor_cents: 1490, plano: "pro", periodo: "mensal", metodo: "cartao", pago_em: new Date(deps.agora()).toISOString(), cliente: null,
  };
  const e = p === "vendus" ? vendus.lerCriado(await deps.pedir(vendus.criar(c.credenciais.api!, compra, c.opcoes, iva, true))) : await emitirMoloni(compra, c, iva, deps, true);
  if (e.estado !== "emitida") throw new Falha("ensaio", e.motivo);
  if (e.valor_cents !== compra.valor_cents) throw new Falha("ensaio", `o total deu ${e.valor_cents === null ? "sem valor" : (e.valor_cents / 100).toFixed(2)} em vez de 14.90`);
  return r(200, { ok: true });
}

// ---------------------------------------------------------------------------------------
// Emitir

async function faturasStripe(deps: Deps): Promise<{ lista: FaturaStripe[]; mais: boolean }> {
  if (!deps.stripe) return { lista: [], mais: false };
  const res = await deps.stripe("/v1/invoices?status=paid&limit=100");
  const dados = (res.json as { data?: unknown; has_more?: unknown } | null) ?? {};
  if (res.status !== 200 || !Array.isArray(dados.data)) throw new Falha("stripe", motivoErro(res));
  const planoDe = await deps.planoDe();
  return { lista: dados.data.map((x) => lerFaturaStripe(x, planoDe)).filter((x) => x !== null), mais: dados.has_more === true };
}

/** Os últimos pagamentos com cartão, com os dados que o cliente deu no Stripe (nada se guarda). */
async function listaCartao(deps: Deps): Promise<Saida> {
  const { lista, mais } = await faturasStripe(deps);
  const estados = lista.length ? await deps.estados(lista.map((f) => f.id)) : {};
  return r(200, { ok: true, mais, lista: lista.map((f) => ({ ...f, fatura: estados[f.id] ?? null })) });
}

async function lerCompra(id: string, iva: Iva, deps: Deps): Promise<Compra> {
  let base: Omit<Compra, "cliente">;
  let dados: Parameters<typeof clienteDaCompra>[0];
  if (id.startsWith("LM")) {
    const c = await deps.compra(id);
    if (!c) throw new Falha("compra");
    if (!c.conta) throw new Falha("a_mao", "conta");
    base = { id, valor_cents: c.valor_cents, plano: c.plano, periodo: c.periodo, metodo: c.metodo, pago_em: c.pago_em };
    dados = c;
  } else {
    if (!deps.stripe) throw new Falha("stripe");
    const res = await deps.stripe(`/v1/invoices/${encodeURIComponent(id)}`);
    if (res.status !== 200) throw new Falha(res.status === 404 ? "compra" : "stripe", motivoErro(res));
    const f = lerFaturaStripe(res.json, await deps.planoDe());
    if (!f || f.id !== id) throw new Falha("compra");
    if (f.motivo) throw new Falha("a_mao", f.motivo);
    base = { id, valor_cents: f.valor_cents, plano: f.plano, periodo: f.periodo, metodo: "cartao", pago_em: f.pago_em };
    dados = f.cliente;
  }
  const cl = clienteDaCompra(dados, iva);
  if (!cl.ok) throw new Falha("a_mao", cl.motivo);
  return { ...base, cliente: cl.cliente };
}

async function emitir(id: string, admin: string, deps: Deps): Promise<Saida> {
  const ligado = await deps.config();
  if (!ligado) throw new Falha("desligado");
  const c = await lerConfig(ligado.programa, deps);
  const iva = completo(c);
  const compra = await lerCompra(id, iva, deps);
  const reserva = await deps.reservar(id, c.programa, compra.valor_cents);
  if (reserva !== "ok" && reserva !== "procurar") throw new Falha(reserva === "emitida" ? "ja_emitida" : reserva);
  let e: Emissao;
  try {
    e = c.programa === "vendus" ? await emitirVendus(compra, c, iva, deps) : await emitirMoloni(compra, c, iva, deps, false);
  } catch (x) {
    // Só chega aqui o que falha ANTES de pedir o documento (quem o pede trata as suas falhas).
    e = { estado: reserva === "procurar" ? "incerta" : "erro", motivo: x instanceof Falha ? `${x.codigo} ${x.motivo}`.trim() : "sem resposta do programa" };
  }
  if (e.estado !== "emitida") {
    await deps.fechar(id, admin, { estado: e.estado, motivo: e.motivo });
    throw new Falha(e.estado === "erro" ? "recusada" : "incerta", e.motivo);
  }
  let gravada = false;
  try { gravada = await deps.fechar(id, admin, { estado: "emitida", documento: e.documento, numero: e.numero }); } catch (x) {
    console.error("faturacao: emitida mas por gravar", id, x instanceof Error ? x.message.slice(0, 80) : "");
  }
  const outroValor = e.valor_cents !== compra.valor_cents;
  return r(200, { ok: true, numero: e.numero, ...(!gravada ? { aviso: "por_gravar" } : outroValor ? { aviso: "valor" } : {}) });
}

async function emitirVendus(compra: Compra, c: Config, iva: Iva, deps: Deps): Promise<Emissao> {
  const chave = c.credenciais.api!;
  const la = vendus.lerProcura(await deps.pedir(vendus.procurar(chave, compra.id, false)), compra.id);
  if (la === null) throw new Falha("programa", "a procura não respondeu");
  if (la.length > 1 || (la.length === 1 && !la[0].valido)) {
    return { estado: "incerta", motivo: `no Vendus já há documentos desta compra, anulados ou repetidos: ${la.map((x) => x.doc.numero).join(", ")}` };
  }
  if (la.length === 1) return la[0].doc;
  try {
    return vendus.lerCriado(await deps.pedir(vendus.criar(chave, compra, c.opcoes, iva, false)));
  } catch {
    return { estado: "incerta", motivo: "sem resposta do Vendus" };
  }
}

/** Cria em rascunho, confere o total e o cliente, e só depois fecha. `ensaio`: apaga o rascunho no fim. */
async function emitirMoloni(compra: Compra, c: Config, iva: Iva, deps: Deps, ensaio: boolean): Promise<Emissao> {
  const token = await tokenMoloni(c, deps);
  const o = c.opcoes;
  const company_id = o.empresa;
  const m = (caminho: string, dados: Record<string, unknown>) => deps.pedir(moloni.pedido(token, caminho, { company_id, ...dados }));
  const lista = async (caminho: string, dados: Record<string, unknown>) => {
    const res = await m(caminho, dados);
    if (res.status !== 200 || !Array.isArray(res.json)) throw new Falha("programa", `${caminho} ${motivoErro(res)}`);
    return res.json as Record<string, unknown>[];
  };
  const ler = async (doc: string) => moloni.lerDocumento(await m("invoiceReceipts/getOne", { document_id: doc }), doc);
  const apagar = async (doc: string) => moloni.valido(await m("invoiceReceipts/delete", { document_id: doc }));

  if (!ensaio) {
    const la = (await lista("invoiceReceipts/getAll", { our_reference: compra.id })).filter((x) => x.our_reference === compra.id);
    const docs = await Promise.all(la.map(async (x) => ({ id: String(x.document_id), d: await ler(String(x.document_id)) })));
    if (docs.some((x) => !x.d || x.d.referencia !== compra.id)) throw new Falha("programa", "a procura não respondeu");
    const fechados = docs.filter((x) => !x.d!.rascunho);
    if (fechados.length > 1 || (fechados.length === 1 && !fechados[0].d!.fechado)) return { estado: "incerta", motivo: "há documentos fechados ou anulados com esta compra no Moloni: vê lá" };
    if (fechados.length === 1) {
      const d = fechados[0].d!;
      return d.numero ? { estado: "emitida", documento: fechados[0].id, numero: d.numero, valor_cents: d.valor_cents } : { estado: "incerta", motivo: "documento sem número" };
    }
    // Rascunhos de tentativas nossas (têm o número desta compra): saem antes de criar outro.
    for (const x of docs) if (!(await apagar(x.id))) throw new Falha("programa", "há um rascunho desta compra no Moloni que não se deixa apagar");
  }

  // Cliente: pelo NIF exato; se houver mais do que uma ficha, não se escolhe por ninguém.
  const vat = compra.cliente?.nif ?? "999999990";
  const fichas = (await lista("customers/getByVat", { vat })).filter((x) => String(x.vat ?? "").replace(/^PT/i, "") === vat);
  if (fichas.length > 1) throw new Falha("programa", `há ${fichas.length} fichas de cliente com o NIF ${vat} no Moloni: junta-as lá`);
  let cliente = fichas.length === 1 ? String(fichas[0].customer_id) : null;
  if (!cliente) {
    const prox = await m("customers/getNextNumber", {});
    const numero = String((prox.json as Record<string, unknown> | null)?.number ?? "");
    if (!/^[A-Za-z0-9 ./_-]{1,20}$/.test(numero)) throw new Falha("programa", `número de cliente ${motivoErro(prox)}`);
    const res = await m("customers/insert", moloni.cliente(compra, o, numero));
    cliente = moloni.criado(res, "customer_id");
    if (!cliente) throw new Falha("programa", `cliente ${motivoErro(res)}`);
  }
  const reference = moloni.referencia(compra);
  const artigos = (await lista("products/getByReference", { reference, exact: 1 })).filter((x) => x.reference === reference);
  let artigo = artigos.length === 1 ? String(artigos[0].product_id) : null;
  if (!artigo) {
    let categoria: string | null = (await lista("productCategories/getAll", { parent_id: 0 })).filter((x) => x.name === "LapsMate").map((x) => String(x.category_id))[0] ?? null;
    if (!categoria) {
      const res = await m("productCategories/insert", { parent_id: 0, name: "LapsMate" });
      categoria = moloni.criado(res, "category_id");
      if (!categoria) throw new Falha("programa", `categoria ${motivoErro(res)}`);
    }
    const res = await m("products/insert", moloni.artigo(compra, o, iva, categoria));
    artigo = moloni.criado(res, "product_id");
    if (!artigo) throw new Falha("programa", `artigo ${motivoErro(res)}`);
  }

  const dados = moloni.documento(compra, o, iva, { cliente, artigo }, deps.agora());
  // Em rascunho não há documento fiscal: uma falha aqui pode repetir-se.
  const criado = await m("invoiceReceipts/insert", { ...dados, status: 0 });
  const doc = moloni.criado(criado, "document_id");
  if (!doc) return { estado: "erro", motivo: motivoErro(criado) };
  const rasc = await ler(doc);
  const total = rasc?.valor_cents ?? null;
  if (!rasc?.rascunho || total !== compra.valor_cents || rasc.nif !== vat || ensaio) {
    const apagado = await apagar(doc);
    if (!ensaio || !rasc?.rascunho || total !== compra.valor_cents || rasc.nif !== vat) {
      return { estado: "erro", motivo: `o rascunho não bate certo (total ${total === null ? "?" : (total / 100).toFixed(2)}, NIF ${rasc?.nif || "?"})${apagado ? "" : "; ficou um rascunho no Moloni por apagar"}` };
    }
    return apagado ? { estado: "emitida", documento: doc, numero: "ENSAIO", valor_cents: total } : { estado: "erro", motivo: "o rascunho do ensaio ficou por apagar no Moloni" };
  }
  try {
    const fecho = await m("invoiceReceipts/update", { ...dados, document_id: doc, status: 1 });
    const d = await ler(doc);
    if (d?.fechado && d.numero) return { estado: "emitida", documento: doc, numero: d.numero, valor_cents: d.valor_cents };
    if (d?.rascunho) return { estado: "erro", motivo: `não fechou: ${motivoErro(fecho)}` };
    return { estado: "incerta", motivo: motivoErro(fecho) };
  } catch {
    return { estado: "incerta", motivo: "sem resposta do Moloni ao fechar" };
  }
}
