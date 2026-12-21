// Função do Supabase (Deno): POST /functions/v1/clips, chamada pela app do PC (sem CORS: não
// é para o browser). Exige o JWT do piloto (verify_jwt ligado, e verificado outra vez aqui).
// A lógica está em handler.ts. Segredos só do ambiente: SUPABASE_URL, SUPABASE_ANON_KEY e
// SUPABASE_SERVICE_ROLE_KEY (os três já existem em todas as funções do Supabase).

import { createClient } from "npm:@supabase/supabase-js@2";
import { type Confirmacao, type Deps, type ErroReserva, handle } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
/** Pedido maior do que isto não se lê (os pedidos são pequenos: o vídeo vai pelo link). */
const MAX_PEDIDO = 4_096;
const ERROS_RESERVA: readonly ErroReserva[] = ["cheio", "grande", "dados", "muitos", "limite"];

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });

Deno.serve(async (req) => {
  if (req.method !== "POST") return json(405, { erro: "metodo" });
  if (!URL_ || !ANON || !admin) {
    console.error("clips: faltam segredos da função");
    return json(500, { erro: "servidor" });
  }
  const texto = await req.text().catch(() => null);
  if (texto === null || texto.length > MAX_PEDIDO) return json(413, { erro: "dados" });
  let body: unknown = null;
  try {
    body = JSON.parse(texto);
  } catch {
    body = null;
  }
  const token = (req.headers.get("Authorization") ?? "").replace(/^Bearer\s+/i, "");
  const bucket = admin.storage.from("clips");

  const deps: Deps = {
    async piloto() {
      if (!token || token === ANON) return null;
      const asUser = createClient(URL_, ANON, SEM_SESSAO);
      const { data } = await asUser.auth.getUser(token);
      return data?.user && !data.user.is_anonymous ? data.user.id : null;
    },
    async reservar(user, x) {
      const { data, error } = await admin.rpc("reservar_clip_servidor", {
        p_user: user,
        p_momento: x.momento,
        p_tamanho: x.tamanho,
        p_duracao_ms: x.duracao_ms,
        p_gravado_em: x.gravado_em,
      });
      if (error) {
        const m = error.message as ErroReserva;
        if (ERROS_RESERVA.includes(m)) return { erro: m };
        throw new Error(`reservar: ${error.code ?? ""}`);
      }
      const linha = Array.isArray(data) ? data[0] : null;
      if (!linha?.id || !linha?.caminho) throw new Error("reservar: sem resposta");
      return { id: String(linha.id), caminho: String(linha.caminho) };
    },
    async reservado(user, id) {
      const { data, error } = await admin.rpc("clip_reservado_servidor", { p_user: user, p_id: id });
      if (error) throw new Error(`reservado: ${error.code ?? ""}`);
      return typeof data === "string" ? data : null;
    },
    async linkEnvio(caminho) {
      const { data, error } = await bucket.createSignedUploadUrl(caminho);
      return error || !data?.signedUrl ? null : data.signedUrl;
    },
    async confirmar(user, id) {
      const { data, error } = await admin.rpc("confirmar_clip_servidor", { p_user: user, p_id: id });
      if (error) throw new Error(`confirmar: ${error.code ?? ""}`);
      return data as Confirmacao;
    },
    async apagarFicheiro(caminho) {
      const { error } = await bucket.remove([caminho]);
      return !error;
    },
    async esquecer(user, id) {
      const { error } = await admin.rpc("esquecer_clip_servidor", { p_user: user, p_id: id });
      return !error;
    },
  };

  try {
    const r = await handle(body, deps);
    return json(r.status, r.body);
  } catch (e) {
    console.error("clips: falhou", e instanceof Error ? e.message : "erro");
    return json(503, { erro: "tenta mais tarde" });
  }
});
