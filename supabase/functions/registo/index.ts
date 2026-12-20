// Função do Supabase (Deno): POST /functions/v1/registo com o JWT do piloto.
// A lógica está em handler.ts (testada sem Supabase); aqui só se liga ao supabase-js.
//
// Segredos: SUPABASE_URL, SUPABASE_ANON_KEY e SUPABASE_SERVICE_ROLE_KEY vêm do ambiente
// da função (o Supabase põe-nos lá); nunca no código.

import { createClient } from "npm:@supabase/supabase-js@2";
import { type Deps, handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL")!;
const ANON = Deno.env.get("SUPABASE_ANON_KEY")!;
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!;

// ⚠️ Limite por instância (as funções reiniciam): suficiente para travar registos em
// série; em produção, passar para uma tabela/Redis partilhado.
const tentativas = new Map<string, number[]>();
const JANELA_MS = 60 * 60 * 1000;
const MAX_TENTATIVAS = 5;

/** Erros da base de dados → mensagens curtas para o piloto (nunca o erro interno). */
function mensagem(e: { code?: string; message?: string }): string {
  const m = e.message ?? "";
  if (m.includes("pais_fechado")) return "ainda não estamos disponíveis nesse país";
  if (m.includes("morada_obrigatoria")) return "falta a morada";
  if (e.code === "23505" && m.includes("nome_publico")) return "esse nome público já está a ser usado";
  if (e.code === "23505") return "esta conta já está registada";
  return "não foi possível registar; tenta outra vez";
}

Deno.serve(async (req) => {
  if (req.method !== "POST") return new Response("método não permitido", { status: 405 });
  const jwt = req.headers.get("Authorization") ?? "";
  // Cliente com o JWT do piloto: a RLS aplica-se ao registo.
  const asUser = createClient(URL_, ANON, { global: { headers: { Authorization: jwt } } });
  const { data: u } = await asUser.auth.getUser();
  const userId = u?.user?.id ?? null;
  const admin = createClient(URL_, SERVICE);

  const deps: Deps = {
    fetcher: (url, init) => fetch(url, init),
    allow(id) {
      const agora = Date.now();
      const t = (tentativas.get(id) ?? []).filter((x) => agora - x < JANELA_MS);
      t.push(agora);
      tentativas.set(id, t);
      return Promise.resolve(t.length <= MAX_TENTATIVAS);
    },
    async registar(perfil, morada) {
      const { error } = await asUser.rpc("registar", { perfil, morada });
      return error ? { ok: false, erro: mensagem(error) } : { ok: true };
    },
    async marcarValidada(id, fonte) {
      const { error } = await admin
        .from("addresses")
        .update({ validada_em: new Date().toISOString(), fonte })
        .eq("user_id", id);
      if (error) throw error;
    },
  };

  let body: unknown = null;
  try {
    const raw = await req.text();
    if (raw.length > 8_000) return new Response("pedido grande demais", { status: 413 });
    body = JSON.parse(raw);
  } catch {
    body = null;
  }
  const r = await handle(userId, body, deps);
  return new Response(JSON.stringify(r.body), {
    status: r.status,
    headers: { "Content-Type": "application/json" },
  });
});
