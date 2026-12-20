// Função do Supabase (Deno): POST /functions/v1/primeiro-admin, chamada pelo site (servidor)
// com o JWT do piloto. Segredo: PRIMEIRO_ADMIN_CODIGO (pelo menos 24 caracteres; apagar
// depois de criar o primeiro Super Admin). Lógica em handler.ts.

import { createClient } from "npm:@supabase/supabase-js@2";
import { handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEGREDO = Deno.env.get("PRIMEIRO_ADMIN_CODIGO");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

/** O nível da sessão no JWT (já verificado pelo Auth em getUser). */
function aalDe(token: string): string {
  try {
    const p = token.split(".")[1] ?? "";
    const j = JSON.parse(atob(p.replace(/-/g, "+").replace(/_/g, "/")));
    return typeof j?.aal === "string" ? j.aal : "";
  } catch {
    return "";
  }
}

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false });
  if (!URL_ || !ANON || !admin) return json(503, { ok: false });
  if (Number(req.headers.get("Content-Length") ?? "0") > 1_000) return json(413, { ok: false });
  let body: unknown = null;
  try {
    const t = await req.text();
    body = t.length <= 1_000 ? JSON.parse(t) : null;
  } catch {
    body = null;
  }
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  try {
    const r = await handle(body, SEGREDO, {
      async utilizador() {
        if (!token || token === ANON) return null;
        const { data } = await createClient(URL_, ANON, SEM_SESSAO).auth.getUser(token);
        if (!data?.user || data.user.is_anonymous) return null;
        return { id: data.user.id, aal: aalDe(token) };
      },
      async tentativa(user) {
        const { data, error } = await admin.rpc("tentativa_primeiro_admin", { p_user: user });
        if (error) throw new Error(error.code ?? "bd");
        return data === true;
      },
      async criar(user) {
        const { data, error } = await admin.rpc("criar_primeiro_super_admin", { p_user: user });
        if (error) throw new Error(error.code ?? "bd");
        return data === true;
      },
    });
    return json(r.status, r.json);
  } catch (e) {
    console.error("primeiro-admin: falhou", e instanceof Error ? e.message : "erro");
    return json(503, { ok: false, erro: "tenta mais tarde" });
  }
});
