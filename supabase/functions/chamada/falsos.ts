// Falsos para os testes da linha: a base de dados (só o que docs/CHAMADA.md, secção 1, promete a
// estas funções) e a ElevenLabs. Nada sai da máquina. Todos os ids, segredos e números são inventados.

import type { ConfigServidor, EstadoChamada, PorAcertar } from "../_shared/chamada-tipos.ts";
import type { Deps, Rpc } from "./handler.ts";

export const TOKEN_SITE = "segredo-sintetico-do-site-000000000000";
export const JWT_PILOTO = "jwt.sintetico.piloto";
export const JWT_ADMIN = "jwt.sintetico.admin";
export const PILOTO = "00000000-0000-4000-8000-0000000000c1";
export const CHAMADA = "00000000-0000-4000-8000-0000000000a1";
export const CONVERSA = "conv_sintetica0001";
export const BILHETE = "bilhete-sintetico";
export const CHAVE = "chave_sintetica_da_elevenlabs_0000";
export const SEGREDO_WEBHOOK = "wsec_sintetico0123456789";
export const VOZES = { engenheiro: "vozSintetica00", voz1: "vozSintetica01", voz2: "vozSintetica02", voz3: "vozSintetica03" };
export const BASE = "https://projeto.example/functions/v1";

type Args = Record<string, unknown>;
type Chamou = { nome: string; args: Args; quem: "servico" | "admin" };

/** `respostas` troca a resposta de uma função (para recusar ou falhar). */
export function baseFalsa(respostas: Record<string, (a: Args) => unknown> = {}) {
  const chamou: Chamou[] = [];
  const config: ConfigServidor = {
    ligada: true, modelo: "modelo-sintetico", modelo_voz: "eleven_sintetica", max_segundos: 600, creditos_reserva: 6000,
    agentes: { "pt-PT": "agent_sintetico01" }, vozes: { "pt-PT": VOZES }, webhook_id: null, segredo_modelo_id: null,
    chave_elevenlabs: CHAVE, segredo_modelo: null, segredo_webhook: null,
  };
  // Uma chamada só: chega para ver a ordem dos acontecimentos.
  const b = {
    chamou, config, respostas,
    estado: null as EstadoChamada | null,
    conversas: new Map<string, { liquidada: boolean; segundos: number; apagada: boolean }>(),
    reservado: 0,
    gasto: 0,
    porAcertar: [] as PorAcertar[],
    nomes: () => chamou.map((c) => c.nome),
    args: (nome: string) => chamou.filter((c) => c.nome === nome).map((c) => c.args),
  };
  const acertar = () => {
    if (b.estado !== "terminada" || [...b.conversas.values()].some((c) => !c.liquidada)) return;
    b.gasto = [...b.conversas.values()].reduce((s, c) => s + c.segundos, 0);
    b.reservado = 0;
    b.estado = b.gasto === 0 ? "sem_efeito" : "liquidada";
  };
  const fechar = () => {
    if (b.estado !== "a_tocar" && b.estado !== "aberta") return;
    b.estado = b.conversas.size > 0 ? "terminada" : "sem_efeito";
    if (b.estado === "sem_efeito") b.reservado = 0;
  };
  const aceite = (max_s: number, participantes: unknown) =>
    ({ ok: true, chamada: CHAMADA, lingua: "pt-PT", max_s, agente: "agent_sintetico01", vozes: VOZES, participantes });
  const funcoes: Record<string, (a: Args) => unknown> = {
    pedir_chamada(a) {
      b.estado = "a_tocar";
      b.reservado = 600;
      return aceite(600, a.p_participantes);
    },
    retomar_chamada: () => aceite(412, ["pneus"]),
    ligar_conversa(a) {
      b.conversas.set(a.p_conversa as string, { liquidada: false, segundos: 0, apagada: false });
      return { ok: true };
    },
    terminar_chamada() {
      fechar();
      acertar();
      return { estado: b.estado };
    },
    liquidar_conversa(a) {
      const c = b.conversas.get(a.p_conversa as string);
      if (!c) return { ok: false, motivo: "desconhecida" };
      const repetida = c.liquidada;
      if (!repetida) Object.assign(c, { liquidada: true, segundos: a.p_segundos });
      acertar();
      return { ok: true, repetida, estado: b.estado };
    },
    conversa_apagada(a) {
      b.conversas.get(a.p_conversa as string)!.apagada = true;
    },
    chamadas_por_acertar: () => b.porAcertar,
    config_chamada_servidor: () => structuredClone(config),
    guardar_endereco_chamada: () => null,
    is_super_admin: () => true,
    admin_chamada: () => ({ config: { ligada: false }, segredos: { elevenlabs: true, modelo: false, webhook: false }, falta: ["treino"], mes: { segundos: 0, eur: 0, chamadas: 0, pct: 0 } }),
    definir_chamada_config: (a) => void Object.assign(config, a.p),
    guardar_segredo_chamada(a) {
      if (a.p_nome === "modelo") config.segredo_modelo = a.p_valor as string;
      if (a.p_nome === "webhook") config.segredo_webhook = a.p_valor as string;
    },
  };
  const rpc = (quem: Chamou["quem"]): Rpc => async (nome, args = {}) => {
    chamou.push({ nome, args, quem });
    const f = respostas[nome] ?? funcoes[nome];
    if (!f) throw new Error("PGRST202");
    return await f(args);
  };
  return Object.assign(b, { rpc });
}

export type Pedido = { metodo: string; caminho: string; chave: string | null; corpo: unknown };
type Resposta = { status?: number; corpo?: unknown } | (() => Promise<Response>);

export const conversaLida = (mudar: Record<string, unknown> = {}, meta: Record<string, unknown> = {}) => ({
  agent_id: "agent_sintetico01", conversation_id: CONVERSA, status: "done",
  metadata: { call_duration_secs: 312, cost: 2290, cost_fiat: 0.416, termination_reason: "end_call", ...meta },
  transcript: [{ role: "agent", message: "O nosso tempo acabou.", original_message: null, interrupted: false, time_in_call_secs: 305 }],
  ...mudar,
});

/** Responde pelo "MÉTODO caminho" (sem a query). `respostas` troca ou junta respostas. */
export function elevenLabsFalsa(respostas: Record<string, Resposta> = {}) {
  const pedidos: Pedido[] = [];
  const omissao: Record<string, Resposta> = {
    "GET /v1/user/subscription": { corpo: { tier: "creator", character_count: 100_000, character_limit: 120_000 } },
    "GET /v1/convai/conversation/token": { corpo: { token: BILHETE, conversation_id: CONVERSA } },
    [`GET /v1/convai/conversations/${CONVERSA}`]: { corpo: conversaLida() },
    [`DELETE /v1/convai/conversations/${CONVERSA}`]: { corpo: {} },
    "POST /v1/convai/secrets": { corpo: { type: "stored", secret_id: "secret_sintetico01", name: "x" } },
    "POST /v1/workspace/webhooks": { corpo: { webhook_id: "webhook_sintetico01", webhook_secret: SEGREDO_WEBHOOK } },
    "PATCH /v1/workspace/webhooks/webhook_sintetico01": { corpo: { status: "ok" } },
    "POST /v1/convai/agents/create": { corpo: { agent_id: "agent_sintetico01" } },
    "PATCH /v1/convai/agents/agent_sintetico01": { corpo: { agent_id: "agent_sintetico01", name: "x" } },
  };
  const pedir = (async (url: string, init: RequestInit = {}) => {
    const u = new URL(url);
    const metodo = init.method ?? "GET";
    pedidos.push({ metodo, caminho: u.pathname + u.search, chave: new Headers(init.headers).get("xi-api-key"), corpo: init.body ? JSON.parse(init.body as string) : null });
    const r = u.origin === "https://api.elevenlabs.io" ? respostas[`${metodo} ${u.pathname}`] ?? omissao[`${metodo} ${u.pathname}`] : respostas[url];
    if (!r) throw new TypeError(`pedido inesperado: ${metodo} ${url}`);
    if (typeof r === "function") return await r();
    return new Response(typeof r.corpo === "string" ? r.corpo : JSON.stringify(r.corpo ?? {}), { status: r.status ?? 200 });
  }) as typeof fetch;
  return { pedir, pedidos, linhas: () => pedidos.map((p) => `${p.metodo} ${p.caminho.split("?")[0]}`) };
}

export function deps(base: ReturnType<typeof baseFalsa>, el: ReturnType<typeof elevenLabsFalsa>, mudar: Partial<Deps> = {}): Deps {
  return {
    segredoSite: TOKEN_SITE,
    base: BASE,
    rpc: base.rpc("servico"),
    rpcDe: (jwt) => jwt === JWT_ADMIN ? base.rpc("admin") : async (nome) => {
      if (jwt === JWT_PILOTO && nome === "falta_2fa") return false;
      throw new Error("PGRST301");
    },
    piloto: async (jwt) => jwt === JWT_PILOTO ? PILOTO : null,
    pedir: el.pedir,
    ...mudar,
  };
}

export const doSite = (corpo: unknown, cabecalhos: Record<string, string> = {}) =>
  new Request(`${BASE}/chamada`, {
    method: "POST",
    headers: { Authorization: `Bearer ${TOKEN_SITE}`, "X-Piloto": JWT_PILOTO, "Content-Type": "application/json", ...cabecalhos },
    body: typeof corpo === "string" ? corpo : JSON.stringify(corpo),
  });

/** Junta o que se escreve em console.error durante um teste. */
export function registos(t: { after(f: () => void): void }): string[] {
  const linhas: string[] = [];
  const antes = console.error;
  console.error = (...a: unknown[]) => void linhas.push(a.map(String).join(" "));
  t.after(() => void (console.error = antes));
  return linhas;
}
