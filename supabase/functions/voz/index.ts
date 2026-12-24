// Função do Supabase (Deno): POST /functions/v1/voz, chamada pela app do PC com o JWT do
// piloto. Devolve PCM 16 bits mono 24 kHz (application/octet-stream). A lógica está em
// handler.ts (testada sem Supabase nem ElevenLabs).
// A chave da ElevenLabs, o modelo e a voz de cada língua vêm do Super Admin (chave no
// Vault; public.config_voz_servidor, só para o service_role), lidos no máximo a cada 60 s.
// Reserva, se o painel ainda não tiver nada: ELEVENLABS_API_KEY, ELEVENLABS_MODEL e uma
// ELEVENLABS_VOZ_<LÍNGUA> por língua, com o código em maiúsculas e "_" (ELEVENLABS_VOZ_PT_PT,
// _PT_BR, _ES_ES, _EN_GB…). As línguas aceites são as em beta ou ativas do registo
// (public.linguas, passo 6.7). Sempre do ambiente: SUPABASE_URL, SUPABASE_ANON_KEY,
// SUPABASE_SERVICE_ROLE_KEY.

import { createClient } from "npm:@supabase/supabase-js@2";
import { CODIGO_LINGUA, type Config, FORMATO, handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const CHAVE_AMBIENTE = Deno.env.get("ELEVENLABS_API_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
const vozOk = (v: unknown) => (typeof v === "string" && /^[A-Za-z0-9]{8,64}$/.test(v) ? v : undefined);
/** Nome da variável da voz de reserva de uma língua: "pt-PT" → ELEVENLABS_VOZ_PT_PT. */
const variavelVoz = (l: string) => `ELEVENLABS_VOZ_${l.replace("-", "_").toUpperCase()}`;
/** Vozes de reserva do ambiente: ELEVENLABS_VOZ_PT_PT → "pt-PT". Se o ambiente não se
 *  puder listar, ficam só as das línguas que a base de dados indicar (`configuracao`). */
function vozesDoAmbiente(): Record<string, string | undefined> {
  const vozes: Record<string, string | undefined> = {};
  let tudo: Record<string, string> = {};
  try {
    tudo = Deno.env.toObject();
  } catch {
    console.error("voz: não foi possível listar o ambiente; vozes de reserva só por língua");
  }
  for (const [k, v] of Object.entries(tudo)) {
    const m = /^ELEVENLABS_VOZ_([A-Z]{2})_([A-Z]{2})$/.exec(k);
    if (m && vozOk(v)) vozes[`${m[1].toLowerCase()}-${m[2]}`] = v;
  }
  return vozes;
}
const AMBIENTE: Config = {
  modelo: Deno.env.get("ELEVENLABS_MODEL") ?? "",
  vozes: vozesDoAmbiente(),
  linguas: null,
};

/** A configuração do Super Admin, com o ambiente como reserva; guardada 60 s. */
let guardada: { em: number; cfg: Config; chave: string | undefined } | null = null;
async function configuracao(): Promise<{ cfg: Config; chave: string | undefined }> {
  if (guardada && Date.now() - guardada.em < 60_000) return guardada;
  let painel: { chave?: unknown; modelo?: unknown; vozes?: Record<string, unknown>; linguas?: unknown } = {};
  if (admin) {
    const { data } = await admin.rpc("config_voz_servidor");
    if (data && typeof data === "object") painel = data as typeof painel;
  }
  const chave = typeof painel.chave === "string" && /^[A-Za-z0-9_-]{20,200}$/.test(painel.chave)
    ? painel.chave
    : CHAVE_AMBIENTE;
  const pv = painel.vozes && typeof painel.vozes === "object" ? painel.vozes : {};
  // A voz do painel; sem ela, a do ambiente.
  const vozes: Record<string, string | undefined> = { ...AMBIENTE.vozes };
  for (const l of Array.isArray(painel.linguas) ? painel.linguas : []) {
    if (typeof l === "string" && CODIGO_LINGUA.test(l) && !vozes[l]) {
      try {
        vozes[l] = vozOk(Deno.env.get(variavelVoz(l)));
      } catch { /* sem acesso ao ambiente: sem reserva */ }
    }
  }
  for (const [l, v] of Object.entries(pv)) if (CODIGO_LINGUA.test(l) && vozOk(v)) vozes[l] = vozOk(v);
  // Sem a lista (base de dados sem resposta, ou sem a migração do 6.7): null, vale a voz.
  const linguas = Array.isArray(painel.linguas) && painel.linguas.every((l) => typeof l === "string" && CODIGO_LINGUA.test(l))
    ? (painel.linguas as string[])
    : null;
  const cfg: Config = {
    modelo: typeof painel.modelo === "string" && /^[a-z0-9_]{3,64}$/.test(painel.modelo) ? painel.modelo : AMBIENTE.modelo,
    vozes,
    linguas,
  };
  guardada = { em: Date.now(), cfg, chave };
  return guardada;
}
/** Corpo maior do que isto não se lê (600 caracteres cabem com folga). */
const MAX_CORPO = 8_000;
/** Som maior do que isto não se aceita (1 000 caracteres falados ≈ 2,7–3,7 MB em PCM 24 kHz);
 *  a app e o bucket têm o mesmo limite. */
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
  if (!URL_ || !ANON || !admin) {
    console.error("voz: faltam segredos da função");
    return json(503, { ok: false, erro: "serviço por configurar" });
  }
  const { cfg, chave: CHAVE } = await configuracao().catch(() => ({ cfg: AMBIENTE, chave: CHAVE_AMBIENTE }));
  if (!CHAVE || !cfg.modelo) {
    return json(503, { ok: false, erro: "voz por configurar no Super Admin" });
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
