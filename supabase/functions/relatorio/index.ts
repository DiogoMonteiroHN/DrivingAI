// Função do Supabase (Deno): POST /functions/v1/relatorio, chamada pela app do PC (não pelo
// browser: sem CORS). A app manda a chave pública (anon) e, no "Reportar problema" com
// sessão iniciada, o JWT do piloto. A lógica está em handler.ts (testada sem Supabase).
// Segredos só do ambiente: SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_ROLE_KEY.

import { createClient } from "npm:@supabase/supabase-js@2";
import { type Deps, handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
/** Relatório maior do que isto não se lê (a app guarda no máximo ~200 KB de registo). */
const MAX_BYTES = 300_000;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

async function lerCorpo(req: Request): Promise<string | null> {
  const reader = req.body?.getReader();
  const partes: Uint8Array[] = [];
  let n = 0;
  while (reader) {
    const { done, value } = await reader.read();
    if (done) break;
    n += value.byteLength;
    if (n > MAX_BYTES) {
      await reader.cancel();
      return null;
    }
    partes.push(value);
  }
  const tudo = new Uint8Array(n);
  let i = 0;
  for (const p of partes) {
    tudo.set(p, i);
    i += p.byteLength;
  }
  return new TextDecoder().decode(tudo);
}

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false, erro: "método não permitido" });
  if (!URL_ || !ANON || !admin) {
    console.error("relatorio: faltam segredos da função");
    return json(500, { ok: false, erro: "serviço por configurar" });
  }
  if (Number(req.headers.get("Content-Length") ?? "0") > MAX_BYTES) {
    return json(413, { ok: false, erro: "relatório grande demais" });
  }
  const raw = await lerCorpo(req).catch(() => null);
  if (raw === null) return json(413, { ok: false, erro: "relatório grande demais" });
  let body: unknown = null;
  try {
    body = JSON.parse(raw);
  } catch {
    body = null;
  }

  // Piloto com sessão (só conta no "Reportar problema"); a chave anon não é um piloto.
  let userId: string | null = null;
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  if (token && token !== ANON) {
    const asUser = createClient(URL_, ANON, SEM_SESSAO);
    const { data } = await asUser.auth.getUser(token);
    if (data?.user && !data.user.is_anonymous) userId = data.user.id;
  }

  const deps: Deps = {
    async enviadosHoje(deviceId) {
      const desde = new Date(Date.now() - 24 * 3600 * 1000).toISOString();
      const { count, error } = await admin
        .from("crash_reports")
        .select("id", { count: "exact", head: true })
        .eq("device_id", deviceId)
        .gte("created_at", desde);
      if (error) throw error;
      return count ?? 0;
    },
    async guardar(r) {
      const { error } = await admin.from("crash_reports").insert(r);
      if (error) throw error;
    },
  };

  try {
    const r = await handle(body, userId, deps);
    return json(r.status, r.body);
  } catch (e) {
    console.error("relatorio: falhou a gravar", e instanceof Error ? e.message : "erro");
    return json(503, { ok: false, erro: "tenta mais tarde" });
  }
});
