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

/** A chave e o modelo do painel (uma leitura), com o ambiente como reserva. */
async function config(): Promise<{ chave: string | null; modelo: string }> {
  type Painel = { chave?: unknown; modelo?: unknown };
  const data: Painel | null = admin ? (((await admin.rpc("config_voz_servidor")).data ?? null) as Painel | null) : null;
  const c = data?.chave;
  const m = data?.modelo;
  return {
    chave: typeof c === "string" && /^[A-Za-z0-9_-]{20,200}$/.test(c) ? c : Deno.env.get("ELEVENLABS_API_KEY") ?? null,
    modelo: typeof m === "string" && /^[a-z0-9_]{3,64}$/.test(m) ? m : Deno.env.get("ELEVENLABS_MODEL") ?? "eleven_multilingual_v2",
  };
}

/** Lê o corpo até `max` bytes (também sem Content-Length). */
async function lerAte(req: Request, max: number): Promise<string | null> {
  const reader = req.body?.getReader();
  const partes: Uint8Array[] = [];
  let n = 0;
  while (reader) {
    const { done, value } = await reader.read();
    if (done) break;
    n += value.byteLength;
    if (n > max) {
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
  if (req.method !== "POST") return json(405, { ok: false });
  if (!URL_ || !ANON || !admin) return json(503, { ok: false, erro: "serviço por configurar" });
  if (Number(req.headers.get("Content-Length") ?? "0") > MAX_CORPO) return json(413, { ok: false });
  let body: unknown = null;
  try {
    const t = await lerAte(req, MAX_CORPO);
    body = t === null ? null : JSON.parse(t);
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
        const { chave: k } = await config();
        if (!k) throw new Error("sem chave");
        const r = await fetch("https://api.elevenlabs.io/v1/voices", {
          headers: { "xi-api-key": k },
          signal: AbortSignal.timeout(15_000),
        });
        if (!r.ok) throw new Error(`elevenlabs ${r.status}`);
        return vozesDe(await r.json());
      },
      async amostra(voz, texto) {
        const { chave: k, modelo } = await config();
        if (!k) throw new Error("sem chave");
        const r = await fetch(`https://api.elevenlabs.io/v1/text-to-speech/${voz}?output_format=mp3_44100_128`, {
          method: "POST",
          headers: { "xi-api-key": k, "Content-Type": "application/json", Accept: "audio/mpeg" },
          body: JSON.stringify({
            text: texto,
            model_id: modelo,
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
