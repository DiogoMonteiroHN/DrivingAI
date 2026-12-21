// Função do Supabase (Deno): POST /functions/v1/corrigir-morada, chamada pelo SERVIDOR do
// site com o JWT do piloto. Corpo: {morada: {rua, numero?, complemento?, codigo_postal,
// localidade, regiao?}} (o país não muda). Lógica em handler.ts.
// Publicar com verify_jwt LIGADO; por dentro verifica-se outra vez a sessão no Auth.
// Ambiente: SUPABASE_URL, SUPABASE_ANON_KEY e SUPABASE_SERVICE_ROLE_KEY (o Supabase põe-nos).

import { createClient } from "npm:@supabase/supabase-js@2";
import { handle, type Morada } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;

// Limite por instância (como o registo): 5 correções por hora por conta (cada uma consulta o
// Photon ou o ViaCEP, serviços públicos gratuitos).
const tentativas = new Map<string, number[]>();
function permitir(id: string): boolean {
  const agora = Date.now();
  if (tentativas.size > 10_000) tentativas.clear();
  const t = (tentativas.get(id) ?? []).filter((x) => agora - x < 3_600_000);
  t.push(agora);
  tentativas.set(id, t);
  return t.length <= 5;
}

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false });
  if (!URL_ || !ANON || !admin) return json(500, { ok: false, erro: "configuracao" });
  if (Number(req.headers.get("Content-Length") ?? "0") > 4_000) return json(413, { ok: false });
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  if (!token) return json(401, { ok: false, erro: "sessao" });
  const asUser = createClient(URL_, ANON, { ...SEM_SESSAO, global: { headers: { Authorization: `Bearer ${token}` } } });
  const { data: u, error } = await asUser.auth.getUser(token);
  if (error && (error.status ?? 0) >= 500) return json(503, { ok: false, erro: "contas" });
  const user = u?.user && !u.user.is_anonymous ? u.user : null;
  const texto = await req.text();
  if (texto.length > 4_000) return json(413, { ok: false });
  let body: unknown = null;
  try {
    body = JSON.parse(texto);
  } catch {
    body = null;
  }
  const r = await handle(user?.id ?? null, body, {
    fetcher: (url, init) => fetch(url, init),
    allow: (id) => Promise.resolve(permitir(id)),
    async paisAtual() {
      const { data, error } = await asUser.from("addresses").select("pais").eq("user_id", user!.id).maybeSingle();
      if (error) throw new Error(error.code ?? "ler");
      const p = (data as { pais?: unknown } | null)?.pais;
      return typeof p === "string" ? p.trim().toUpperCase() : null;
    },
    async guardar(m: Morada) {
      const { data, error } = await asUser.from("addresses").update({
        rua: m.rua, numero: m.numero ?? null, complemento: m.complemento ?? null,
        codigo_postal: m.codigo_postal, localidade: m.localidade, regiao: m.regiao ?? null,
      }).eq("user_id", user!.id).select("user_id, validada_em");
      if (!error && Array.isArray(data) && data.length === 1) {
        return { ok: true, validada: (data[0] as { validada_em?: unknown }).validada_em != null };
      }
      if (!error) return { ok: false, erro: "sem_morada", status: 409 };
      if (error.code?.startsWith("22") || error.code === "23514") return { ok: false, erro: "campo", status: 400 };
      return { ok: false, erro: "falhou", status: 500 };
    },
    async marcarValidada(id, fonte, morada) {
      const { data, error } = await admin.rpc("marcar_morada_validada", { uid: id, morada, fonte_: fonte });
      if (error) throw error;
      return data === true;
    },
  }).catch((e) => {
    console.error("corrigir-morada: falhou", e instanceof Error ? e.message.slice(0, 200) : "erro");
    return { status: 500, body: { ok: false, erro: "falhou" } };
  });
  return json(r.status, r.body);
});
