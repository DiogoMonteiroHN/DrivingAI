// Função do Supabase (Deno): POST /functions/v1/chamada-fim, chamada pela ElevenLabs quando uma
// conversa por voz acaba. Publicar com verify_jwt = false: a prova é a assinatura, verificada em
// handler.ts (testado sem Supabase). O segredo do aviso vem do Vault (config_chamada_servidor).

import { createClient } from "npm:@supabase/supabase-js@2";
import type { ConfigServidor } from "../_shared/chamada-tipos.ts";
import { handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, { auth: { persistSession: false, autoRefreshToken: false } }) : null;

async function rpc(nome: string, args: Record<string, unknown> = {}): Promise<unknown> {
  if (!admin) throw new Error("por configurar");
  const { data, error } = await admin.rpc(nome, args);
  if (error) throw new Error(error.code || "bd");
  return data;
}

// Guardado 60 s (5 s se ainda não houver), para pedidos sem assinatura não puxarem pela base de dados.
let guardado: { ate: number; segredo: string | null } | null = null;

Deno.serve((req) =>
  handle(req, {
    async segredo() {
      if (!guardado || Date.now() > guardado.ate) {
        const { segredo_webhook: segredo } = await rpc("config_chamada_servidor") as ConfigServidor;
        guardado = { ate: Date.now() + (segredo ? 60_000 : 5_000), segredo };
      }
      return guardado.segredo;
    },
    async liquidar(c) {
      await rpc("liquidar_conversa", { p_conversa: c.conversa, p_segundos: c.segundos, p_custo_usd: c.custo_usd, p_ouvido: c.ouvido });
    },
    agoraS: () => Math.floor(Date.now() / 1000),
  })
);
