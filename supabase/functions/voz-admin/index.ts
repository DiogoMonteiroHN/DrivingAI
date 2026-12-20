// Função do Supabase (Deno): POST /functions/v1/voz-admin, chamada pelo site (servidor) com
// o JWT do Super Admin. Ações: "vozes" (lista da conta da ElevenLabs) e "amostra" (MP3 de
// uma frase curta, para comparar com a voz gravada). Lógica em handler.ts.

import { createClient } from "npm:@supabase/supabase-js@2";
import { handle } from "./handler.ts";
import { vozesDe } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
const MAX_CORPO = 4_000;
const MAX_SOM = 2 * 1024 * 1024;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

async function chave(): Promise<string | null> {
  if (!admin) return null;
  const { data } = await admin.rpc("config_voz_servidor");
  const c = (data as { chave?: unknown } | null)?.chave;
  if (typeof c === "string" && /^[A-Za-z0-9_-]{20,200}$/.test(c)) return c;
  return Deno.env.get("ELEVENLABS_API_KEY") ?? null;
}

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false });
  if (!URL_ || !ANON || !admin) return json(503, { ok: false, erro: "serviço por configurar" });
  if (Number(req.headers.get("Content-Length") ?? "0") > MAX_CORPO) return json(413, { ok: false });
  let body: unknown = null;
  try {
    const t = await req.text();
    body = t.length <= MAX_CORPO ? JSON.parse(t) : null;
  } catch {
    body = null;
  }
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  try {
    const r = await handle(body, {
      async superAdmin() {
        if (!token || token === ANON) return false;
        // Com o JWT do próprio: is_super_admin exige também o 2FA desta sessão (aal2).
        const comoEle = createClient(URL_, ANON, {
          ...SEM_SESSAO,
          global: { headers: { Authorization: `Bearer ${token}` } },
        });
        const { data } = await comoEle.rpc("is_super_admin");
        return data === true;
      },
      async listar() {
        const k = await chave();
        if (!k) throw new Error("sem chave");
        const r = await fetch("https://api.elevenlabs.io/v1/voices", {
          headers: { "xi-api-key": k },
          signal: AbortSignal.timeout(15_000),
        });
        if (!r.ok) throw new Error(`elevenlabs ${r.status}`);
        return vozesDe(await r.json());
      },
      async amostra(voz, texto) {
        const k = await chave();
        if (!k) throw new Error("sem chave");
        const { data } = await admin.rpc("config_voz_servidor");
        const modelo = (data as { modelo?: unknown } | null)?.modelo;
        const r = await fetch(`https://api.elevenlabs.io/v1/text-to-speech/${voz}?output_format=mp3_44100_128`, {
          method: "POST",
          headers: { "xi-api-key": k, "Content-Type": "application/json", Accept: "audio/mpeg" },
          body: JSON.stringify({
            text: texto,
            model_id: typeof modelo === "string" ? modelo : Deno.env.get("ELEVENLABS_MODEL") ?? "eleven_multilingual_v2",
          }),
          signal: AbortSignal.timeout(20_000),
        });
        if (!r.ok) throw new Error(`elevenlabs ${r.status}`);
        const b = new Uint8Array(await r.arrayBuffer());
        if (b.byteLength === 0 || b.byteLength > MAX_SOM) throw new Error("som inválido");
        return b;
      },
    });
    if ("som" in r) {
      return new Response(new Blob([r.som as Uint8Array<ArrayBuffer>]), {
        status: 200,
        headers: { "Content-Type": "audio/mpeg" },
      });
    }
    return json(r.status, r.json);
  } catch (e) {
    console.error("voz-admin: falhou", e instanceof Error ? e.message : "erro");
    return json(503, { ok: false, erro: "a ElevenLabs não respondeu (chave configurada?)" });
  }
});
