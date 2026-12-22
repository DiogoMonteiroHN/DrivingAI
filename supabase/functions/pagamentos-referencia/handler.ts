// Multibanco e MB WAY (ifthenpay/Eupago). Duas entradas:
// - o servidor do site, com o JWT do piloto: criar um pagamento e "já paguei" (verificar);
//   com o JWT de um Super Admin (2FA): ativar o aviso do ifthenpay, verificar e simular (teste);
// - o aviso de pagamento dos fornecedores, sem sessão: só toca à campainha. O plano só muda
//   depois de o fornecedor responder que aquele pedido foi pago.
import {
  type Chaves, type Emitida, estadoDaConsulta, type EstadoConsulta, type Fornecedor, ID_ORDEM, lerCriado, type Metodo, type Modo, type Ordem,
  ordemDoAvisoEupago, type Pedido, pedidoConsulta, pedidoCriar, pedidosAtivarAviso, type Resposta, telemovel,
} from "../_shared/referencias.ts";

export type AVerificar = Ordem & { estado: string; verificar: boolean; espera?: boolean };
export interface Deps {
  /** https://…/functions/v1/pagamentos-referencia (para o endereço do aviso). */
  base: string;
  agora(): number;
  allow(id: string): boolean;
  eSuperAdmin(): Promise<boolean>;
  chaves(f: Fornecedor, modo: Modo): Promise<Chaves>;
  criar(user: string, plano: string, periodo: string, metodo: Metodo): Promise<
    { estado: string; id: string | null; valor_cents: number | null; fornecedor: Fornecedor | null; modo: Modo | null }>;
  emitida(id: string, e: Emitida): Promise<boolean>;
  semPagamento(id: string, estado: "expirado" | "recusado" | "erro"): Promise<void>;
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
    case "admin_verificar": case "admin_simular": case "admin_aviso": break;
    default: return r(400, { ok: false, erro: "pedido" });
  }
  if (!(await deps.eSuperAdmin())) return r(403, { ok: false, erro: "admin" });
  if (b.acao === "admin_aviso") return await ativarAviso(deps);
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
  const c = await deps.criar(user, plano, periodo, metodo);
  if (c.estado !== "ok" || !c.id || !c.valor_cents || !c.fornecedor || !c.modo) {
    return r(ERRO_CRIAR[c.estado] ?? 500, { ok: false, erro: c.estado in ERRO_CRIAR ? c.estado : "falhou" });
  }
  const agora = deps.agora();
  const o: Ordem = { id: c.id, fornecedor: c.fornecedor, metodo, modo: c.modo, valor_cents: c.valor_cents };
  try {
    const p = pedidoCriar(o, await deps.chaves(c.fornecedor, c.modo), tel, agora);
    if (!p) throw new Error("sem chave");
    const lido = lerCriado(o, await deps.pedir(p), agora);
    if (!lido.ok) {
      console.error(`pagamentos-referencia: ${c.fornecedor} ${metodo} recusou: ${lido.codigo}`);
      await deps.semPagamento(c.id, "erro");
      return r(502, { ok: false, erro: "fornecedor" });
    }
    if (!(await deps.emitida(c.id, lido.emitida))) throw new Error("emitida");
    return r(200, { ok: true, id: c.id });
  } catch (e) {
    // Sem resposta a tempo, não se sabe se o pedido ficou feito: não se mostra nada para pagar.
    console.error(`pagamentos-referencia: ${c.fornecedor} ${metodo} ${c.id} falhou:`, e instanceof Error ? e.message.slice(0, 120) : "erro");
    await deps.semPagamento(c.id, "erro");
    return r(502, { ok: false, erro: "fornecedor" });
  }
}

/** Pergunta ao fornecedor e aplica. Devolve o estado do pedido (null se não existe). */
async function verificar(id: string, user: string | null, deps: Deps): Promise<string | null> {
  const o = await deps.aVerificar(id, user);
  if (!o) return null;
  if (!o.verificar) return o.espera ? "espera" : o.estado;
  const p = pedidoConsulta(o, await deps.chaves(o.fornecedor, o.modo));
  if (!p) return o.estado;
  let v: EstadoConsulta;
  try {
    v = estadoDaConsulta(o, await deps.pedir(p));
  } catch {
    v = "erro";
  }
  if (v === "erro") console.error(`pagamentos-referencia: consulta ${o.fornecedor} ${o.metodo} ${id} sem resposta que sirva`);
  if (v === "pago") {
    const c = await deps.confirmar(id);
    return c === "repetido" ? "pago" : c;
  }
  if (v === "expirado" || v === "recusado") {
    await deps.semPagamento(id, v);
    return v;
  }
  return v === "erro" ? "erro_consulta" : o.estado;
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
  let id: string | null;
  if (fornecedor === "ifthenpay") {
    const k = query.get("key") ?? "";
    const certa = (await deps.chaves("ifthenpay", "real")).aviso;
    if (!certa || !iguais(k, certa)) return 403;
    id = query.get("orderId");
    if (!id || !ID_ORDEM.test(id)) return 400;
  } else {
    id = ordemDoAvisoEupago(query, corpo);
    if (!id) return 400;
  }
  const v = await verificar(id, null, deps);
  if (v === null) return 404;
  if (v === "pago" || v === "pago_sem_efeito" || v === "recusado" || v === "expirado") return 200;
  // Ainda não aparece pago do lado deles (ou sem resposta): 503 para voltarem a avisar.
  return 503;
}

function iguais(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}
