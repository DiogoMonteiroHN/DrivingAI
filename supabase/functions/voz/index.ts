// Função do Supabase (Deno): POST /functions/v1/voz, chamada pela app do PC com o JWT do
// piloto. Devolve PCM 16 bits mono 24 kHz (application/octet-stream). A lógica está em
// handler.ts (testada sem Supabase nem ElevenLabs).
// Segredos só do ambiente: SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_ROLE_KEY,
// ELEVENLABS_API_KEY, ELEVENLABS_MODEL e as vozes por língua ELEVENLABS_VOZ_PT_PT,
// ELEVENLABS_VOZ_PT_BR, ELEVENLABS_VOZ_ES_ES, ELEVENLABS_VOZ_EN_GB (ids escolhidos pelo
// Diogo na conta da ElevenLabs; nenhum é inventado aqui).

import { createClient } from "npm:@supabase/supabase-js@2";
import { type Config, FORMATO, handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const CHAVE = Deno.env.get("ELEVENLABS_API_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
const voz = (k: string) => {
  const v = Deno.env.get(k);
  return v && /^[A-Za-z0-9]{8,64}$/.test(v) ? v : undefined;
};
const cfg: Config = {
  modelo: Deno.env.get("ELEVENLABS_MODEL") ?? "",
  vozes: {
    "pt-PT": voz("ELEVENLABS_VOZ_PT_PT"),
    "pt-BR": voz("ELEVENLABS_VOZ_PT_BR"),
    "es-ES": voz("ELEVENLABS_VOZ_ES_ES"),
    "en-GB": voz("ELEVENLABS_VOZ_EN_GB"),
  },
};
/** Corpo maior do que isto não se lê (600 caracteres cabem com folga). */
const MAX_CORPO = 8_000;
/** Som maior do que isto não se aceita (600 caracteres falados ≈ 1 MB em PCM 24 kHz). */
const MAX_SOM = 4 * 1024 * 1024;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

async function lerAte(r: Response | Request, max: number): Promise<Uint8Array | null> {
  const reader = r.body?.getReader();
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
  return tudo;
}

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false, erro: "método não permitido" });
  if (!URL_ || !ANON || !admin || !CHAVE || !cfg.modelo) {
    console.error("voz: faltam segredos da função");
    return json(503, { ok: false, erro: "serviço por configurar" });
  }
  if (Number(req.headers.get("Content-Length") ?? "0") > MAX_CORPO) return json(413, { ok: false, erro: "pedido grande demais" });
  const raw = await lerAte(req, MAX_CORPO).catch(() => null);
  if (!raw) return json(400, { ok: false, erro: "pedido ilegível" });
  let body: unknown = null;
  try {
    body = JSON.parse(new TextDecoder().decode(raw));
  } catch {
    body = null;
  }
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  const limite = (code?: string) => (code === "LR429" ? "limite" : "ok") as "ok" | "limite";

  try {
    const r = await handle(body, cfg, {
      async piloto() {
        if (!token || token === ANON) return null;
        const { data, error } = await createClient(URL_, ANON, SEM_SESSAO).auth.getUser(token);
        // O Auth em baixo não é "sessão inválida": 503, para a app não tentar renovar.
        if (error && !data?.user && (error.status === undefined || error.status >= 500)) {
          throw new Error("auth indisponível");
        }
        return data?.user && !data.user.is_anonymous ? data.user.id : null;
      },
      async pedir(user) {
        const { data, error } = await admin.rpc("pedir_voz", { p_user: user });
        if (error && error.code !== "LR429") throw new Error(error.code ?? "bd");
        if (!error && data === "plano") return "plano";
        return limite(error?.code);
      },
      async gastar(user, chars) {
        const { error } = await admin.rpc("gastar_voz", { p_user: user, p_chars: chars });
        if (error && error.code !== "LR429") throw new Error(error.code ?? "bd");
        return limite(error?.code);
      },
      async cacheLer(chave) {
        const { data } = await admin.storage.from("voz-cache").download(chave);
        if (!data || data.size > MAX_SOM) return null;
        return new Uint8Array(await data.arrayBuffer());
      },
      async cacheGuardar(chave, som) {
        await admin.storage.from("voz-cache").upload(chave, som, {
          contentType: "application/octet-stream",
          upsert: false,
        });
      },
      async sintetizar(voz, modelo, texto) {
        const r = await fetch(
          `https://api.elevenlabs.io/v1/text-to-speech/${voz}?output_format=${FORMATO}`,
          {
            method: "POST",
            headers: { "xi-api-key": CHAVE, "Content-Type": "application/json", Accept: "application/octet-stream" },
            body: JSON.stringify({ text: texto, model_id: modelo }),
            signal: AbortSignal.timeout(20_000),
          },
        );
        if (!r.ok) throw new Error(`elevenlabs ${r.status}`);
        const som = await lerAte(r, MAX_SOM);
        if (!som) throw new Error("som grande demais");
        return som;
      },
      async sha256(texto) {
        const h = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(texto));
        return Array.from(new Uint8Array(h), (b) => b.toString(16).padStart(2, "0")).join("");
      },
    });
    if ("erro" in r) return json(r.status, { ok: false, erro: r.erro });
    return new Response(new Blob([r.som as Uint8Array<ArrayBuffer>]), {
      status: 200,
      headers: { "Content-Type": "application/octet-stream", "X-Voz-Cache": r.cache ? "1" : "0" },
    });
  } catch (e) {
    console.error("voz: falhou", e instanceof Error ? e.message : "erro");
    return json(503, { ok: false, erro: "tenta mais tarde" });
  }
});
