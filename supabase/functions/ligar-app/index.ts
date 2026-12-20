// Função do Supabase (Deno): POST /functions/v1/ligar-app, chamada pela app do PC (não pelo
// browser: sem CORS). A lógica está em handler.ts (testada sem Supabase).
// Ambiente (nunca no código): SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_ROLE_KEY e
// IP_HASH_SECRET (aleatório, só para o hash do IP).
//
// A sessão da app nasce aqui sem palavra-passe: o admin gera um link mágico (generateLink,
// NÃO envia e-mail) e troca-o logo por uma sessão (verifyOtp). A CONFIRMAR no primeiro
// deploy com contas de teste: com 2FA (a sessão da app fica aal1), com uma recuperação de
// palavra-passe em curso, e o limite de verificações do Auth (todas saem deste servidor:
// subir no painel). Fixar também verify_jwt desta função conforme a chave pública usada.

import { createClient } from "npm:@supabase/supabase-js@2";
import { type Deps, handle } from "./handler.ts";
import { hashIp, ipDoCliente, paisDoCliente } from "../_shared/ip.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
// Segredo só para o hash do IP (trocá-lo só reinicia os contadores). Sem ele, a função não
// arranca: nunca reutilizar a chave do servidor para isto.
const SEGREDO_IP = Deno.env.get("IP_HASH_SECRET");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
const MAX_BYTES = 1_000;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json", "Cache-Control": "no-store" },
  });

/** Id da sessão dentro do access_token (claim session_id). */
function sessionId(jwt: string): string | null {
  try {
    const b64 = jwt.split(".")[1].replace(/-/g, "+").replace(/_/g, "/");
    const id = JSON.parse(atob(b64)).session_id;
    return typeof id === "string" && /^[0-9a-f-]{36}$/.test(id) ? id : null;
  } catch {
    return null;
  }
}

/** Só o estado e o código de um erro do Auth (nunca tokens nem e-mails). */
const resumo = (e: unknown) => {
  const x = e as { status?: number; code?: string } | null;
  return `${x?.status ?? "?"} ${x?.code ?? ""}`.trim();
};

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { ok: false, erro: "método não permitido" });
  if (!URL_ || !ANON || !admin || !SEGREDO_IP) {
    console.error("ligar-app: faltam segredos da função");
    return json(500, { ok: false, erro: "serviço por configurar" });
  }
  if (Number(req.headers.get("Content-Length") ?? "0") > MAX_BYTES) {
    return json(413, { ok: false, erro: "pedido grande demais" });
  }
  const raw = await req.text().catch(() => "");
  if (new TextEncoder().encode(raw).length > MAX_BYTES) return json(413, { ok: false, erro: "pedido grande demais" });
  let body: unknown = null;
  try {
    body = JSON.parse(raw);
  } catch {
    body = null;
  }

  // O sal muda à meia-noite UTC: os limites por IP recomeçam aí (aceitável).
  const ipHash = await hashIp(ipDoCliente(req.headers), SEGREDO_IP);
  const pais = paisDoCliente(req.headers);

  const deps: Deps = {
    aleatorio: (n) => crypto.getRandomValues(new Uint8Array(n)),
    async sha256Hex(s) {
      const d = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s)));
      return Array.from(d, (b) => b.toString(16).padStart(2, "0")).join("");
    },
    async criar(deviceHash, userCode, versao) {
      const { data, error } = await admin.rpc("criar_ligacao", {
        p_device_hash: deviceHash,
        p_user_code: userCode,
        p_ip_hash: ipHash,
        p_pais: pais,
        p_versao: versao,
      });
      if (error) throw error;
      return data === "ok" || data === "limite" ? data : "repetido";
    },
    async levantar(deviceHash) {
      const { data, error } = await admin
        .rpc("levantar_ligacao", { p_device_hash: deviceHash, p_ip_hash: ipHash })
        .single();
      if (error) throw error;
      const r = data as { estado: string; piloto: string | null };
      return { estado: r.estado, piloto: r.piloto };
    },
    async sessao(piloto) {
      const { data: u, error: e1 } = await admin.auth.admin.getUserById(piloto);
      const email = u?.user?.email;
      if (e1 || !email) {
        console.error("ligar-app: getUserById", resumo(e1));
        return null;
      }
      const { data: link, error: e2 } = await admin.auth.admin.generateLink({ type: "magiclink", email });
      const hash = link?.properties?.hashed_token;
      if (e2 || !hash) {
        console.error("ligar-app: generateLink", resumo(e2));
        return null;
      }
      const anon = createClient(URL_, ANON, SEM_SESSAO);
      const { data: v, error: e3 } = await anon.auth.verifyOtp({ token_hash: hash, type: "email" });
      const s = v?.session;
      const sid = s ? sessionId(s.access_token) : null;
      if (e3 || !s || !sid) {
        console.error("ligar-app: verifyOtp", resumo(e3));
        return null;
      }
      return { access_token: s.access_token, refresh_token: s.refresh_token, expires_in: s.expires_in, session_id: sid };
    },
    async entregar(deviceHash, sid) {
      const { data, error } = await admin.rpc("entregar_ligacao", { p_device_hash: deviceHash, p_session: sid });
      if (error) {
        // Não se sabe se ficou entregue: só apaga a sessão se não estiver na lista de PCs.
        await admin.rpc("anular_sessao_ligacao", { p_session: sid });
        throw error;
      }
      return data === true;
    },
  };

  try {
    const r = await handle(body, deps);
    return json(r.status, r.body);
  } catch (e) {
    console.error("ligar-app: falhou", resumo(e));
    return json(503, { ok: false, erro: "tenta mais tarde" });
  }
});
