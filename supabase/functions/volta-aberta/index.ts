// Função do Supabase (Deno): POST /functions/v1/volta-aberta, chamada pelo servidor do site
// com o JWT do piloto, para ler a telemetria de uma volta aberta para estudar (2.8). Lógica
// em handler.ts. Publicar com verify_jwt LIGADO (o gateway recusa pedidos sem JWT válido);
// por dentro confirma-se outra vez o piloto.
// Ambiente: SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_ROLE_KEY (o Supabase põe-nos).

import { createClient } from "npm:@supabase/supabase-js@2";
import { decompress } from "npm:fzstd@0.1.1";
import { handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
const MAX_PEDIDO = 200;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false });
  if (!URL_ || !ANON || !admin) return json(503, { ok: false, erro: "serviço por configurar" });
  if (Number(req.headers.get("Content-Length") ?? "0") > MAX_PEDIDO) return json(413, { ok: false });
  let body: unknown = null;
  try {
    const t = await req.text();
    body = t.length > MAX_PEDIDO ? null : JSON.parse(t);
  } catch {
    body = null;
  }
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  try {
    const r = await handle(body, {
      async piloto() {
        if (!token || token === ANON) return null;
        const { data, error } = await createClient(URL_, ANON, SEM_SESSAO).auth.getUser(token);
        if (error && !data?.user && (error.status === undefined || error.status >= 500)) {
          throw new Error("auth indisponível");
        }
        return data?.user && !data.user.is_anonymous ? data.user.id : null;
      },
      async permitir(user) {
        const { data, error } = await admin.rpc("volta_aberta_pedido", { p_user: user });
        if (error) throw new Error(error.code ?? "bd");
        return data === true;
      },
      async ficheiroDaVoltaAberta(volta) {
        const { data, error } = await admin
          .from("laps")
          .select("ficheiro_storage")
          .eq("id", volta)
          .eq("partilhada", true)
          .eq("valida", true)
          .not("tempo_ms", "is", null)
          .maybeSingle();
        if (error) throw new Error(error.code ?? "bd");
        const c = (data as { ficheiro_storage?: unknown } | null)?.ficheiro_storage;
        return typeof c === "string" ? c : null;
      },
      descomprimir(bytes, max) {
        try {
          // Destino de tamanho fixo: a biblioteca não escreve para lá dele, digam os quadros do
          // ficheiro o que disserem (o tamanho declarado é só o do primeiro).
          return decompress(bytes, new Uint8Array(max));
        } catch {
          return null;
        }
      },
      async descarregar(caminho, max) {
        const { data, error } = await admin.storage.from("laps").download(caminho);
        if (error || !data || data.size > max) return null;
        return new Uint8Array(await data.arrayBuffer());
      },
    });
    if ("bytes" in r) {
      return new Response(new Uint8Array(r.bytes), {
        status: 200,
        headers: { "Content-Type": "application/octet-stream", "Cache-Control": "private, no-store" },
      });
    }
    return json(r.status, r.body);
  } catch (e) {
    console.error("volta-aberta: falhou", e instanceof Error ? e.message : "erro");
    return json(503, { ok: false, erro: "tenta mais tarde" });
  }
});
