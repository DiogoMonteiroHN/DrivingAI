// Multibanco e MB WAY (ifthenpay/Eupago). Duas entradas:
// - o servidor do site, com o JWT do piloto: criar um pagamento e "já paguei" (verificar);
//   com o JWT de um Super Admin (2FA): ativar o aviso do ifthenpay, verificar e simular (teste);
// - o aviso de pagamento dos fornecedores, sem sessão: toca à campainha, e o plano muda depois de
//   o fornecedor responder que aquele pedido foi pago. O do ifthenpay traz uma chave secreta: com
//   ela e o RequestId do pedido, vale como confirmação se a consulta ainda não o souber.
import {
  type Aviso, avisoEupago, avisoIfthenpay, type Chaves, type Emitida, estadoDaConsulta, estadoDosPagamentos, type EstadoConsulta, type Fornecedor, ID_ORDEM, lerCriado, type Metodo, type Modo, type Ordem,
  type Pedido, pedidoConsulta, pedidoCriar, pedidoPagamentos, pedidosAtivarAviso, type Resposta, telemovel,
} from "../_shared/referencias.ts";

export type AVerificar = Ordem & { estado: string; verificar: boolean; espera?: boolean };
export interface Deps {
  /** https://…/functions/v1/pagamentos-referencia (para o endereço do aviso). */
  base: string;
  agora(): number;
  allow(id: string): boolean;
  eSuperAdmin(): Promise<boolean>;
  chaves(f: Fornecedor, modo: Modo): Promise<Chaves>;
  /** HMAC do telemóvel (para o limite por número; o número nunca se guarda). */
  hashTelemovel(tel: string): Promise<string>;
  /** Fecha as páginas de pagamento com cartão ainda abertas do piloto, para não pagar duas vezes. */
  fecharCheckouts(user: string): Promise<void>;
  criar(user: string, plano: string, periodo: string, metodo: Metodo, hash: string | null): Promise<
    { estado: string; id: string | null; valor_cents: number | null; fornecedor: Fornecedor | null; modo: Modo | null }>;
  emitida(id: string, e: Emitida): Promise<boolean>;
  semPagamento(id: string, estado: "expirado" | "recusado" | "erro" | "incerto"): Promise<void>;
  /** O fornecedor respondeu, e ainda não está pago. */
  consultada(id: string): Promise<void>;
  aRever(): Promise<string[]>;
  reembolso(id: string): Promise<boolean>;
  guardarEndereco(url: string): Promise<void>;
  aVerificar(id: string, user: string | null): Promise<AVerificar | null>;
  confirmar(id: string): Promise<string>;
  chaveAviso(): Promise<string>;
  marcarAviso(ativo: boolean): Promise<void>;
  /** Pede ao fornecedor (JSON; se a resposta for texto, vem em `json` como texto). Lança se não responder. */
  pedir(p: Pedido): Promise<Resposta>;
}
export type Saida = { status: number; corpo: Record<string, unknown> };
const r = (status: number, corpo: Record<string, unknown>): Saida => ({ status, corpo });

const ERRO_CRIAR: Record<string, number> = { sem_perfil: 403, pais: 403, metodo: 409, preco: 503, ja_tem: 409, lugar_equipa: 409 };

export async function handle(user: { id: string } | null, body: unknown, deps: Deps): Promise<Saida> {
  if (!user) return r(401, { ok: false, erro: "sessao" });
  const b = body && typeof body === "object" ? body as Record<string, unknown> : {};
  if (!deps.allow(user.id)) return r(429, { ok: false, erro: "muitas" });
  const id = typeof b.id === "string" && ID_ORDEM.test(b.id) ? b.id : null;
  switch (b.acao) {
    case "criar": return await criar(user.id, b, deps);
    case "verificar": {
      if (!id) return r(400, { ok: false, erro: "pedido" });
      const v = await verificar(id, user.id, deps);
      return v ? r(200, { ok: true, estado: v }) : r(404, { ok: false, erro: "pedido" });
    }
    case "admin_verificar": case "admin_simular": case "admin_aviso": case "admin_ronda": break;
    default: return r(400, { ok: false, erro: "pedido" });
  }
  if (!(await deps.eSuperAdmin())) return r(403, { ok: false, erro: "admin" });
  if (b.acao === "admin_aviso") return await ativarAviso(deps);
  if (b.acao === "admin_ronda") {
    await deps.guardarEndereco(deps.base);
    return r(200, { ok: true });
  }
  if (!id) return r(400, { ok: false, erro: "pedido" });
  if (b.acao === "admin_verificar") {
    const v = await verificar(id, null, deps);
    return v ? r(200, { ok: true, estado: v }) : r(404, { ok: false, erro: "pedido" });
  }
  // Simular um pagamento: só pedidos do modo de teste (que só os Super Admins conseguem abrir).
  const o = await deps.aVerificar(id, null);
  if (!o) return r(404, { ok: false, erro: "pedido" });
  if (!o.verificar) return r(409, { ok: false, erro: o.espera ? "espera" : "estado" });
  if (o.modo !== "teste") return r(403, { ok: false, erro: "modo" });
  return r(200, { ok: true, estado: await deps.confirmar(id) });
}

async function criar(user: string, b: Record<string, unknown>, deps: Deps): Promise<Saida> {
  const { plano, periodo, metodo } = b;
  if ((plano !== "pro" && plano !== "equipa") || (periodo !== "mensal" && periodo !== "anual") || (metodo !== "multibanco" && metodo !== "mbway")) {
    return r(400, { ok: false, erro: "pedido" });
  }
  const tel = metodo === "mbway" ? telemovel(b.telemovel) : null;
  if (metodo === "mbway" && !tel) return r(400, { ok: false, erro: "telemovel" });
  const c = await deps.criar(user, plano, periodo, metodo, tel ? await deps.hashTelemovel(tel) : null);
  if (c.estado !== "ok" || !c.id || !c.valor_cents || !c.fornecedor || !c.modo) {
    return r(ERRO_CRIAR[c.estado] ?? 500, { ok: false, erro: c.estado in ERRO_CRIAR ? c.estado : "falhou" });
  }
  const agora = deps.agora();
  const o: Ordem = { id: c.id, fornecedor: c.fornecedor, metodo, modo: c.modo, valor_cents: c.valor_cents };
  // Sem isto, quem deixou o pagamento com cartão a meio podia pagar as duas coisas.
  await deps.fecharCheckouts(user).catch(() => console.error("pagamentos-referencia: checkouts do Stripe por fechar"));
  let seguiu = false;
  try {
    const p = pedidoCriar(o, await deps.chaves(c.fornecedor, c.modo), tel, agora);
    if (!p) throw new Error("sem chave");
    seguiu = true;
    const res = await deps.pedir(p);
    const lido = lerCriado(o, res, agora);
    if (!lido.ok) {
      console.error(`pagamentos-referencia: ${c.fornecedor} ${metodo} recusou: ${lido.codigo}`);
      // Uma resposta 5xx, ou que não se percebe, não diz se o pedido MB WAY seguiu para o telemóvel.
      if (metodo === "mbway" && (res.status >= 500 || !res.json || typeof res.json !== "object")) throw new Error(lido.codigo);
      await deps.semPagamento(c.id, "erro");
      return r(502, { ok: false, erro: "fornecedor" });
    }
    if (!(await deps.emitida(c.id, lido.emitida))) throw new Error("emitida");
    return r(200, { ok: true, id: c.id });
  } catch (e) {
    // Sem resposta a tempo não se sabe se o pedido ficou feito. No Multibanco ninguém viu a
    // referência, por isso ninguém a paga; no MB WAY pode ter chegado ao telemóvel e ser aceite.
    console.error(`pagamentos-referencia: ${c.fornecedor} ${metodo} ${c.id} falhou:`, e instanceof Error ? e.message.slice(0, 120) : "erro");
    const incerto = seguiu && metodo === "mbway";
    await deps.semPagamento(c.id, incerto ? "incerto" : "erro");
    return incerto ? r(200, { ok: true, id: c.id, incerto: true }) : r(502, { ok: false, erro: "fornecedor" });
  }
}

/** Pergunta ao fornecedor e aplica. Devolve o estado do pedido (null se não existe). `pista`: a
 *  referência que veio no aviso, para um pedido de que não chegámos a ter a resposta. */
async function verificar(id: string, user: string | null, deps: Deps, pista?: Aviso): Promise<string | null> {
  const lida = await deps.aVerificar(id, user);
  if (!lida) return null;
  if (!lida.verificar) return lida.espera && lida.estado !== "pago" && lida.estado !== "pago_sem_efeito" ? "espera" : lida.estado;
  // Só o MB WAY pode ficar sem resposta. A pista vale porque: no Eupago a consulta devolve o
  // nosso número; no ifthenpay o aviso vem com a chave secreta.
  const semDados = lida.metodo === "mbway" && !lida.referencia && !lida.pedido_id;
  const o = semDados && pista ? { ...lida, referencia: pista.referencia, pedido_id: pista.pedido_id } : lida;
  const chaves = await deps.chaves(o.fornecedor, o.modo);
  const p = pedidoConsulta(o, chaves);
  if (!p) return o.estado;
  // Multibanco do ifthenpay: pergunta-se também pela lista dos pagamentos concluídos, ao mesmo
  // tempo (cada pergunta pode demorar até 12 s). Basta uma das duas dizer que este foi pago.
  const p2 = pedidoPagamentos(o, chaves);
  const [v1, v2] = await Promise.all([
    perguntar(deps, p, (x) => estadoDaConsulta(o, x)),
    p2 ? perguntar(deps, p2, (x) => estadoDosPagamentos(o, x)) : Promise.resolve(null),
  ]);
  if (p2 && v1 !== v2) console.warn(`pagamentos-referencia: ${id}: referências ${v1}, pagamentos ${v2}`);
  // Sem um "pago", manda a primeira: é ela que diz se a referência existe e está por pagar.
  const v: EstadoConsulta = v2 === "pago" ? "pago" : v1;
  if (v === "erro") console.error(`pagamentos-referencia: consulta ${o.fornecedor} ${o.metodo} ${id} sem resposta que sirva`);
  if (v === "pago") {
    if (o !== lida) await deps.emitida(id, { entidade: null, referencia: o.referencia ?? null, pedido_id: o.pedido_id ?? null, expira_em: new Date(deps.agora()).toISOString() });
    const c = await deps.confirmar(id);
    return c === "repetido" ? "pago" : c;
  }
  if (v === "expirado" || v === "recusado") {
    await deps.semPagamento(id, v);
    return v;
  }
  if (v === "erro") return "erro_consulta";
  await deps.consultada(id);
  return o.estado;
}

async function perguntar(deps: Deps, p: Pedido, ler: (x: Resposta) => EstadoConsulta): Promise<EstadoConsulta> {
  try {
    return ler(await deps.pedir(p));
  } catch {
    return "erro";
  }
}

async function ativarAviso(deps: Deps): Promise<Saida> {
  const aviso = await deps.chaveAviso();
  const pedidos = pedidosAtivarAviso({ ...(await deps.chaves("ifthenpay", "real")), aviso }, deps.base);
  if (pedidos.length === 0) return r(409, { ok: false, erro: "chaves" });
  for (const p of pedidos) {
    const x = await deps.pedir(p).catch(() => ({ status: 0, json: null }));
    // Documentado: texto "OK: Callback is activated with success".
    if (x.status !== 200 || typeof x.json !== "string" || !/^"?OK\b/i.test(x.json.trim())) {
      console.error(`pagamentos-referencia: aviso ${String(p.corpo?.paymentMethod)} não ativado: ${x.status}`);
      await deps.marcarAviso(false);
      return r(502, { ok: false, erro: "fornecedor" });
    }
  }
  await deps.marcarAviso(true);
  return r(200, { ok: true });
}

/** Aviso de pagamento. 200 só quando ficou tratado: com outro código o fornecedor volta a tentar. */
export async function aviso(fornecedor: Fornecedor, query: URLSearchParams, corpo: unknown, deps: Deps): Promise<number> {
  let a: Aviso | null;
  if (fornecedor === "ifthenpay") {
    const k = query.get("key") ?? "";
    const certa = (await deps.chaves("ifthenpay", "real")).aviso;
    if (!certa || !iguais(k, certa)) return 403;
    a = avisoIfthenpay(query);
  } else {
    a = avisoEupago(query, corpo);
  }
  if (!a) return 400;
  if (a.reembolso) return await avisoReembolso(a.id, deps);
  const v = await verificar(a.id, null, deps, a);
  if (v === null) return 404;
  if (v === "pago" || v === "pago_sem_efeito" || v === "recusado" || v === "expirado") return 200;
  // O aviso do ifthenpay com a chave secreta certa e o RequestId deste pedido chega para
  // confirmar: só avisam quando está pago, e a lista deles pode atrasar-se. O que protege é a
  // chave (só no Vault e no ifthenpay); o RequestId liga o aviso ao pedido, não é segredo.
  // Se a consulta disse que foi recusado ou expirou, já saiu em cima.
  if (fornecedor === "ifthenpay" && a.pedido_id && await confirmarPeloAviso(a.id, a.pedido_id, deps)) return 200;
  // Ainda não aparece pago do lado deles (ou sem resposta): 503 para voltarem a avisar.
  return 503;
}

const POR_PAGAR = new Set(["pendente", "substituido", "expirado"]);
async function confirmarPeloAviso(id: string, pedidoId: string, deps: Deps): Promise<boolean> {
  const o = await deps.aVerificar(id, null);
  if (!o || o.fornecedor !== "ifthenpay" || o.modo !== "real" || !POR_PAGAR.has(o.estado) || !o.pedido_id || !iguais(o.pedido_id, pedidoId)) return false;
  console.warn(`pagamentos-referencia: ${id}: confirmado pelo aviso; a consulta ainda não o dá como pago`);
  const c = await deps.confirmar(id);
  return c === "pago" || c === "repetido" || c === "pago_sem_efeito";
}

/** Reembolso feito no Eupago: confirma-se com eles e fica uma anomalia (o plano não muda sozinho). */
async function avisoReembolso(id: string, deps: Deps): Promise<number> {
  const o = await deps.aVerificar(id, null);
  if (!o) return 404;
  if (o.estado !== "pago" && o.estado !== "pago_sem_efeito") return 200;
  if (o.espera) return 503;
  const p = pedidoConsulta(o, await deps.chaves(o.fornecedor, o.modo));
  const x = p ? await deps.pedir(p).catch(() => null) : null;
  if (!x) return 503;
  const v = estadoDaConsulta(o, x);
  if (v === "recusado") await deps.reembolso(id);
  return v === "erro" ? 503 : 200;
}

/** A ronda (pg_cron, de 5 em 5 min): pergunta pelos pedidos que estão na hora. Devolve quantos. */
export async function ronda(deps: Deps): Promise<number> {
  const ids = await deps.aRever();
  for (let i = 0; i < ids.length; i += 5) {
    await Promise.all(ids.slice(i, i + 5).map((id) => verificar(id, null, deps).catch((e) => {
      console.error(`pagamentos-referencia: ronda ${id}:`, e instanceof Error ? e.message.slice(0, 80) : "erro");
    })));
  }
  return ids.length;
}

function iguais(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}
