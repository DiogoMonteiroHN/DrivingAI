// Função do Supabase (Deno): POST /functions/v1/chamada, chamada pelo servidor do site (ligar,
// religar e fechar a conversa por voz, e as ações do Super Admin), e /functions/v1/chamada/ronda,
// chamada pelo pg_cron. Nunca pelo browser (sem CORS). Publicar com verify_jwt = false: a prova é
// verificada em handler.ts (testado sem Supabase nem ElevenLabs).
// Ambiente: SITE_SERVIDOR_TOKEN e o que o Supabase põe (SUPABASE_URL, SUPABASE_ANON_KEY,
// SUPABASE_SERVICE_ROLE_KEY). A chave e os segredos da ElevenLabs vêm do Vault.

import { createClient, type SupabaseClient } from "npm:@supabase/supabase-js@2";
import { handle, type Rpc } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEGREDO = Deno.env.get("SITE_SERVIDOR_TOKEN")?.trim() || null;
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;

const rpcCom = (c: SupabaseClient): Rpc => async (nome, args = {}) => {
  const { data, error } = await c.rpc(nome, args);
  if (error) throw new Error(error.code || "bd");
  return data;
};

Deno.serve(async (req) => {
  if (!URL_ || !ANON || !admin) {
    console.error("chamada: faltam as variáveis do Supabase");
    return new Response(JSON.stringify({ ok: false, erro: "falhou" }), { status: 502, headers: { "Content-Type": "application/json" } });
  }
  return await handle(req, {
    segredoSite: SEGREDO,
    base: `${URL_}/functions/v1`,
    rpc: rpcCom(admin),
    rpcDe: (jwt) => rpcCom(createClient(URL_, ANON, { ...SEM_SESSAO, global: { headers: { Authorization: `Bearer ${jwt}` } } })),
    async piloto(jwt) {
      if (!jwt || jwt === ANON) return null;
      const { data, error } = await createClient(URL_, ANON, SEM_SESSAO).auth.getUser(jwt);
      // O Auth em baixo não é "sessão inválida".
      if (error && !data?.user && (error.status === undefined || error.status >= 500)) throw new Error("auth");
      return data?.user && !data.user.is_anonymous ? data.user.id : null;
    },
    pedir: fetch,
  });
});
