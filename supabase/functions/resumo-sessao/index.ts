// Função do Supabase (Deno): POST /functions/v1/resumo-sessao, chamada pela app do PC com o
// JWT do piloto no fim de cada sessão gravada. Lógica em handler.ts (testada sem Supabase).
// Ambiente: SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_ROLE_KEY (o Supabase põe-nos).

import { createClient } from "npm:@supabase/supabase-js@2";
import { handle } from "./handler.ts";
import type { Guardado } from "../_shared/resumo.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
const MAX_BYTES = 2_000;

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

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
  if (Number(req.headers.get("Content-Length") ?? "0") > MAX_BYTES) return json(413, { ok: false });
  let body: unknown = null;
  try {
    const t = await lerAte(req, MAX_BYTES);
    if (t === null) return json(413, { ok: false });
    body = JSON.parse(t);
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
      async sessao(user, session) {
        const { data, error } = await admin.rpc("sessao_para_resumo", { p_user: user, p_session: session }).single();
        if (error) throw new Error(error.code ?? "bd");
        const s = data as { estado: string; tipo: string | null; voltas_validas: number | null; voltas_total: number | null };
        return { estado: s.estado, tipo: s.tipo ?? "", voltas_validas: s.voltas_validas ?? 0, voltas_total: s.voltas_total ?? 0 };
      },
      async guardar(user, session, tipo, resumo, eventos, pontos) {
        const { data, error } = await admin.rpc("guardar_resumo", {
          p_user: user,
          p_session: session,
          p_tipo: tipo,
          p_resumo: resumo,
          p_eventos: eventos,
          p_pontos: pontos,
        });
        if (error) throw new Error(error.code ?? "bd");
        return typeof data === "string" ? data : "erro";
      },
      async programas(user, pontos) {
        const { error } = await admin.rpc("atribuir_pontos_programas", { p_user: user, p_pontos: pontos });
        if (error) throw new Error(error.code ?? "bd");
      },
      async resumos(user) {
        const { data, error } = await admin.rpc("resumos_para_licenca", { p_user: user });
        if (error) throw new Error(error.code ?? "bd");
        const d = (data ?? {}) as { lista?: unknown; ate?: unknown; programas?: unknown };
        return {
          lista: (Array.isArray(d.lista) ? d.lista : []) as Guardado[],
          ate: typeof d.ate === "number" ? d.ate : 0,
          programas: typeof d.programas === "number" ? d.programas : 0,
        };
      },
      hoje: () => new Date().toISOString().slice(0, 10),
      async gravarLicenca(user, ate, programas, l) {
        const { error } = await admin.rpc("gravar_licenca", {
          p_user: user,
          p_ate: ate,
          p_programas: programas,
          p_nivel: l.nivel,
          p_pontos: l.pontos,
          p_seguranca: l.seguranca,
          p_corridas: l.corridas_limpas,
        });
        if (error) throw new Error(error.code ?? "bd");
      },
    });
    return json(r.status, r.body);
  } catch (e) {
    console.error("resumo-sessao: falhou", e instanceof Error ? e.message : "erro");
    return json(503, { ok: false, erro: "tenta mais tarde" });
  }
});
