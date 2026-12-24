// Função do Supabase (Deno): POST /functions/v1/chamada-modelo (e …/chat/completions), chamada só
// pelo agente de voz da ElevenLabs. Publicar com verify_jwt = false: a prova é o segredo do modelo
// (Authorization: Bearer …), verificado em handler.ts, onde está toda a lógica (testada sem rede).
// Ambiente: SUPABASE_URL e SUPABASE_SERVICE_ROLE_KEY (o Supabase põe-nos). O segredo e o modelo
// vêm de config_chamada_servidor() e a chave da Anthropic de config_ia_servico() (Vault).

import Anthropic from "npm:@anthropic-ai/sdk@1.23.0";
import { createClient } from "npm:@supabase/supabase-js@2";
import type { ConfigServidor, ResultadoTurno } from "../_shared/chamada-tipos.ts";
import { type Deps, handle, PRAZOS } from "./handler.ts";

declare const EdgeRuntime: { waitUntil(trabalho: Promise<unknown>): void } | undefined;

const URL_ = Deno.env.get("SUPABASE_URL");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const admin = URL_ && SERVICE
  ? createClient(URL_, SERVICE, { auth: { persistSession: false, autoRefreshToken: false } })
  : null;

class ErroBd extends Error {
  status: string;
  constructor(codigo: string) {
    super("bd");
    this.status = codigo;
  }
}

async function rpc(nome: string, args: Record<string, unknown> = {}): Promise<unknown> {
  if (!admin) throw new ErroBd("por configurar");
  const { data, error } = await admin.rpc(nome, args).abortSignal(AbortSignal.timeout(5_000));
  if (error) throw new ErroBd(error.code || "sem resposta");
  return data;
}

/** Guardada 60 s (5 s se ainda faltar o segredo ou se a leitura falhou, com o que já se sabia). */
let guardada: { ate: number; segredo: string | null; modelo: string; cliente: Anthropic | null } | null = null;
async function config() {
  if (guardada && Date.now() < guardada.ate) return guardada;
  try {
    const [c, ia] = await Promise.all([rpc("config_chamada_servidor"), rpc("config_ia_servico")]);
    const { segredo_modelo: segredo, modelo } = c as ConfigServidor;
    const chave = (ia as { chave?: unknown } | null)?.chave;
    const cliente = typeof chave === "string" && chave ? new Anthropic({ apiKey: chave, maxRetries: 0 }) : null;
    guardada = { ate: Date.now() + (segredo ? 60_000 : 5_000), segredo, modelo, cliente };
  } catch (e) {
    if (!guardada) throw e;
    guardada.ate = Date.now() + 5_000;
  }
  return guardada;
}

const deps: Deps = {
  config,
  turno: async (conversa, posicao, chave, piloto, ouvido) =>
    await rpc("turno_chamada", { p_conversa: conversa, p_posicao: posicao, p_chave: chave, p_piloto: piloto, p_ouvido: ouvido }) as ResultadoTurno,
  async guardar(turno, tipo, frases, decisoes, uso, fim, ouvidas) {
    await rpc("guardar_turno", { p_turno: turno, p_tipo: tipo, p_frases: frases, p_decisoes: decisoes, p_uso: uso, p_fim: fim, p_ouvidas: ouvidas });
  },
  async *ia(pedido, sinal) {
    const { cliente } = await config();
    if (!cliente) throw new ErroBd("sem chave");
    try {
      yield* cliente.messages.stream(pedido, { signal: sinal });
    } catch (e) {
      // A chave pode ter mudado no painel: ler outra vez no próximo pedido.
      if (e instanceof Anthropic.AuthenticationError && guardada) guardada.ate = 0;
      throw e;
    }
  },
  depois(trabalho) {
    if (typeof EdgeRuntime !== "undefined") EdgeRuntime.waitUntil(trabalho);
  },
  agora: () => Date.now(),
  prazos: PRAZOS,
};

Deno.serve((req) => handle(req, deps));
