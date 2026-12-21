// Função do Supabase (Deno): POST /functions/v1/registo com o JWT do piloto.
// A lógica está em handler.ts (testada sem Supabase); aqui só se liga ao supabase-js.
//
// Ambiente (nunca no código): SUPABASE_URL, SUPABASE_ANON_KEY e SUPABASE_SERVICE_ROLE_KEY
// (o Supabase põe-nos), e ORIGENS_PERMITIDAS = origens do site separadas por vírgulas
// (ex.: "https://lapsmate.com,https://www.lapsmate.com") para o CORS.

import { createClient } from "npm:@supabase/supabase-js@2";
import { type Deps, handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const ORIGENS = (Deno.env.get("ORIGENS_PERMITIDAS") ?? "").split(",").map((o) => o.trim()).filter(Boolean);
const MAX_BYTES = 8_000;
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };

// Cliente do servidor: um por instância (não guarda estado do pedido).
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;

// ⚠️ Limite por instância (as funções reiniciam): trava registos em série; em produção,
// passar para uma tabela partilhada.
const tentativas = new Map<string, number[]>();
const JANELA_MS = 60 * 60 * 1000;
const MAX_TENTATIVAS = 5;
const MAX_CHAVES = 10_000;

function permitir(id: string): boolean {
  const agora = Date.now();
  if (tentativas.size > MAX_CHAVES) {
    for (const [k, v] of tentativas) if (v.every((x) => agora - x >= JANELA_MS)) tentativas.delete(k);
  }
  const t = (tentativas.get(id) ?? []).filter((x) => agora - x < JANELA_MS);
  t.push(agora);
  tentativas.set(id, t);
  return t.length <= MAX_TENTATIVAS;
}

/** Erros da base de dados → mensagem curta e estado HTTP (nunca o erro interno). */
function mensagem(e: { code?: string; message?: string }): { erro: string; status: number } {
  const m = e.message ?? "";
  if (m.includes("pais_fechado")) return { erro: "ainda não estamos disponíveis nesse país", status: 400 };
  if (m.includes("morada_obrigatoria")) return { erro: "falta a morada", status: 400 };
  if (m.includes("lingua_indisponivel")) return { erro: "campo inválido: lingua", status: 400 };
  if (e.code === "23505" && m.includes("nome_publico")) return { erro: "esse nome público já está a ser usado", status: 409 };
  if (e.code === "23505") return { erro: "esta conta já está registada", status: 409 };
  if (e.code?.startsWith("22") || e.code === "23514") return { erro: "há um campo com um valor impossível", status: 400 };
  return { erro: "não foi possível registar; tenta outra vez", status: 500 };
}

function cors(req: Request): Record<string, string> {
  const origem = req.headers.get("Origin") ?? "";
  return ORIGENS.includes(origem)
    ? {
      "Access-Control-Allow-Origin": origem,
      "Access-Control-Allow-Methods": "POST, OPTIONS",
      "Access-Control-Allow-Headers": "authorization, apikey, content-type, x-client-info",
      "Access-Control-Max-Age": "600",
      Vary: "Origin",
    }
    : { Vary: "Origin" };
}

function json(req: Request, status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json", ...cors(req) },
  });
}

Deno.serve(async (req) => {
  if (req.method === "OPTIONS") return new Response(null, { status: 204, headers: cors(req) });
  if (req.method !== "POST") return json(req, 405, { ok: false, erro: "método não permitido" });
  if (!URL_ || !ANON || !admin) {
    console.error("registo: faltam segredos da função (SUPABASE_URL/ANON/SERVICE_ROLE)");
    return json(req, 500, { ok: false, erro: "serviço por configurar" });
  }
  const tamanho = Number(req.headers.get("Content-Length") ?? "0");
  if (tamanho > MAX_BYTES) return json(req, 413, { ok: false, erro: "pedido grande demais" });

  // Sessão primeiro: o corpo só se lê de quem tem sessão.
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  if (!token) return json(req, 401, { ok: false, erro: "sessão em falta" });
  const asUser = createClient(URL_, ANON, {
    ...SEM_SESSAO,
    global: { headers: { Authorization: `Bearer ${token}` } },
  });
  const { data: u, error: authErr } = await asUser.auth.getUser(token);
  if (authErr && authErr.status !== undefined && authErr.status >= 500) {
    return json(req, 503, { ok: false, erro: "serviço de contas indisponível; tenta daqui a pouco" });
  }
  const user = u?.user ?? null;
  if (!user || user.is_anonymous) return json(req, 401, { ok: false, erro: "sessão em falta" });

  // Corpo limitado em BYTES (não em caracteres), lido aos poucos.
  let raw = "";
  try {
    const reader = req.body?.getReader();
    const partes: Uint8Array[] = [];
    let n = 0;
    while (reader) {
      const { done, value } = await reader.read();
      if (done) break;
      n += value.byteLength;
      if (n > MAX_BYTES) {
        await reader.cancel();
        return json(req, 413, { ok: false, erro: "pedido grande demais" });
      }
      partes.push(value);
    }
    const tudo = new Uint8Array(n);
    let i = 0;
    for (const p of partes) {
      tudo.set(p, i);
      i += p.byteLength;
    }
    raw = new TextDecoder().decode(tudo);
  } catch {
    return json(req, 400, { ok: false, erro: "pedido inválido" });
  }
  let body: unknown = null;
  try {
    body = JSON.parse(raw);
  } catch {
    body = null;
  }

  // A língua está no registo (public.linguas) em beta ou ativa (passo 6.7).
  async function linguaDisponivel(codigo: string): Promise<boolean> {
    const { data, error } = await admin!.rpc("lingua_disponivel", { p_codigo: codigo });
    if (error) throw error;
    return data === true;
  }
  const deps: Deps = {
    fetcher: (url, init) => fetch(url, init),
    allow: (id) => Promise.resolve(permitir(id)),
    async registar(perfil, morada) {
      const { error } = await asUser.rpc("registar", { perfil, morada });
      if (!error) return { ok: true };
      const m = mensagem(error);
      return { ok: false, erro: m.erro, status: m.status };
    },
    async marcarValidada(id, fonte, morada) {
      // Só marca se a morada guardada ainda for exatamente a validada (sem corrida).
      const { data, error } = await admin.rpc("marcar_morada_validada", { uid: id, morada, fonte_: fonte });
      if (error) throw error;
      return data === true;
    },
    linguaDisponivel,
    async linguaDoPais(pais) {
      const { data, error } = await admin.from("countries").select("lingua").eq("code", pais).maybeSingle();
      if (error) throw error;
      const lingua = (data as { lingua?: unknown } | null)?.lingua;
      if (typeof lingua !== "string") return null;
      return (await linguaDisponivel(lingua)) ? lingua : null;
    },
  };

  const r = await handle(user.id, body, deps);
  return json(req, r.status, r.body);
});
