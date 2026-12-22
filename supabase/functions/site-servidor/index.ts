// Função do Supabase (Deno): POST /functions/v1/site-servidor, chamada só pelo servidor do
// site (Vercel), nunca pelo browser (sem CORS). Publicar com verify_jwt = false: a prova é o
// segredo partilhado (Authorization: Bearer <SITE_SERVIDOR_TOKEN>). A lógica está em
// handler.ts (testada sem Supabase).
// Segredos só do ambiente: SUPABASE_URL, SUPABASE_SERVICE_ROLE_KEY e SITE_SERVIDOR_TOKEN.

import { createClient } from "npm:@supabase/supabase-js@2";
import { handle, MAX_BYTES, verificar } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
// Sem espaços nem mudanças de linha à volta (como no site): um valor colado com um "\n" no
// fim não pode dar 401 para sempre.
const SEGREDO = Deno.env.get("SITE_SERVIDOR_TOKEN")?.trim() || null;
const admin = URL_ && SERVICE
  ? createClient(URL_, SERVICE, { auth: { persistSession: false, autoRefreshToken: false } })
  : null;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

class ErroBd extends Error {}

Deno.serve(async (req) => {
  if (!admin) {
    console.error("site-servidor: faltam SUPABASE_URL/SUPABASE_SERVICE_ROLE_KEY");
    return json(503, { ok: false, erro: "serviço por configurar" });
  }
  // O segredo antes de ler o corpo: sem ele não se lê nada.
  const recusa = await verificar(req.method, req.headers.get("Authorization"), SEGREDO);
  if (recusa) return json(recusa.status, recusa.body);
  if (Number(req.headers.get("Content-Length") ?? "0") > MAX_BYTES) return json(413, { ok: false, erro: "pedido grande demais" });
  // Lê no máximo MAX_BYTES bytes, mesmo sem Content-Length (corpo em pedaços).
  let corpo: unknown = null;
  try {
    const partes: Uint8Array[] = [];
    let n = 0;
    const leitor = req.body?.getReader();
    while (leitor) {
      const { value, done } = await leitor.read();
      if (done) break;
      n += value.byteLength;
      if (n > MAX_BYTES) {
        await leitor.cancel();
        return json(413, { ok: false, erro: "pedido grande demais" });
      }
      partes.push(value);
    }
    const tudo = new Uint8Array(n);
    let i = 0;
    for (const p of partes) {
      tudo.set(p, i);
      i += p.byteLength;
    }
    const texto = new TextDecoder().decode(tudo);
    corpo = texto ? JSON.parse(texto) : null;
  } catch {
    corpo = null;
  }
  try {
    const r = await handle(req.method, req.headers.get("Authorization"), corpo, {
      segredo: SEGREDO,
      async configDebrief(token) {
        const { data, error } = await admin.rpc("config_debrief_servidor", { p_token: token });
        if (error) throw new ErroBd(error.code);
        return data;
      },
      async limiteLink(ip, par, email) {
        const { data, error } = await admin.rpc("limite_link", { p_ip_hash: ip, p_par_hash: par, p_email_hash: email });
        if (error || typeof data !== "boolean") throw new ErroBd(error?.code ?? "resposta inválida");
        return data;
      },
      async linkEnviado(email) {
        const { error } = await admin.rpc("limite_link_enviado", { p_email_hash: email });
        if (error) throw new ErroBd(error.code);
      },
      async registar2fa(user, desafio) {
        const { data, error } = await admin.rpc("registar_2fa", { p_user: user, p_desafio: desafio });
        if (error) throw new ErroBd(error.code);
        return data === true;
      },
      async marcar2fa(user, session, desafio) {
        const { data, error } = await admin.rpc("marcar_2fa", { p_user: user, p_session: session, p_desafio: desafio });
        if (error) throw new ErroBd(error.code);
        return data === true;
      },
    });
    return json(r.status, r.body);
  } catch (e) {
    // Sem detalhes para fora (nem para os registos: nada de tokens nem hashes).
    console.error("site-servidor: base de dados indisponível", e instanceof ErroBd ? e.message : "");
    return json(502, { ok: false, erro: "base de dados indisponível" });
  }
});
