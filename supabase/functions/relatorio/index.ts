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
/** Relatório maior do que isto não se lê (a app guarda no máximo ~200 KB de registo; a base
 * de dados aceita até 256 KB já guardado). */
const MAX_BYTES = 250_000;
/** Erros da base de dados que não passam por repetir (a app não deve tentar de novo). */
const ERROS_PERMANENTES: Record<string, number> = { "23514": 413, "23503": 400, "22P02": 400, "22023": 400, "22P05": 400 };

class ErroBd extends Error {
  constructor(readonly code: string) {
    super(`erro da base de dados ${code}`);
  }
}

/** Hash do IP com sal que muda todos os dias (o IP em claro nunca se guarda). */
async function hashIp(ip: string, segredo: string): Promise<string> {
  const dia = new Date().toISOString().slice(0, 10);
  const enc = new TextEncoder();
  const chave = await crypto.subtle.importKey("raw", enc.encode(segredo), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const sig = new Uint8Array(await crypto.subtle.sign("HMAC", chave, enc.encode(`${dia}|${ip}`)));
  return Array.from(sig, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** IP do cliente para o limite por IP. Usa o que o proxy de confiança escreve (o cliente não
 * o escolhe): cf-connecting-ip, x-real-ip ou o ÚLTIMO endereço do x-forwarded-for (o
 * primeiro pode vir do cliente). A CONFIRMAR no deploy qual o Supabase põe. Um IPv6 conta
 * pelo prefixo /64 (uma casa tem milhões de endereços). */
function ipDoCliente(h: Headers): string {
  const ip = (h.get("cf-connecting-ip") ?? h.get("x-real-ip") ??
    (h.get("x-forwarded-for") ?? "").split(",").at(-1) ?? "").trim().toLowerCase();
  if (!ip) return "sem-ip";
  if (!ip.includes(":")) return ip;
  // Expande "::" e fica com os 4 primeiros grupos.
  const [a, b = ""] = ip.split("::");
  const esq = a ? a.split(":") : [], dir = b ? b.split(":") : [];
  const grupos = [...esq, ...Array(Math.max(0, 8 - esq.length - dir.length)).fill("0"), ...dir];
  return grupos.slice(0, 4).join(":") + "::/64";
}

function idAleatorio(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
}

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
  let raw: string | null;
  try {
    raw = await lerCorpo(req);
  } catch {
    return json(400, { ok: false, erro: "relatório ilegível" });
  }
  if (raw === null) return json(413, { ok: false, erro: "relatório grande demais" });
  let body: unknown = null;
  try {
    body = JSON.parse(raw);
  } catch {
    body = null;
  }

  const ip = ipDoCliente(req.headers);
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");

  const deps: Deps = {
    // Piloto com sessão; a chave anon não é um piloto. Só se pergunta no "Reportar problema".
    async piloto() {
      if (!token || token === ANON) return null;
      const asUser = createClient(URL_, ANON, SEM_SESSAO);
      const { data } = await asUser.auth.getUser(token);
      return data?.user && !data.user.is_anonymous ? data.user.id : null;
    },
    idAleatorio,
    async guardar(r) {
      const { error } = await admin.rpc("guardar_relatorio", {
        p_device: r.device_id,
        p_limite_pc: r.limite_pc,
        p_ip: await hashIp(ip, SERVICE!),
        p_user: r.user_id,
        p_versao: r.versao,
        p_relatorio: r.relatorio,
      });
      if (error?.code === "LR429") return "limite";
      if (error) throw new ErroBd(error.code ?? "");
      return "ok";
    },
  };

  try {
    const r = await handle(body, deps);
    return json(r.status, r.body);
  } catch (e) {
    const permanente = e instanceof ErroBd ? ERROS_PERMANENTES[e.code] : undefined;
    if (permanente) return json(permanente, { ok: false, erro: "relatório recusado" });
    console.error("relatorio: falhou a gravar", e instanceof Error ? e.message : "erro");
    return json(503, { ok: false, erro: "tenta mais tarde" });
  }
});
