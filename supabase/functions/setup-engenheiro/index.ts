// Função do Supabase (Deno): POST /functions/v1/setup-engenheiro, chamada pelo servidor do
// site com o JWT do piloto. Lógica em handler.ts (testada sem Supabase nem IA).
// Ambiente: SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_ROLE_KEY (o Supabase põe-nos).
// A chave da Anthropic e o modelo vêm do Super Admin → IA do debrief (config_ia_servico).

import Anthropic from "npm:@anthropic-ai/sdk@1.23.0";
import { createClient } from "npm:@supabase/supabase-js@2";
import { handle, type RespostaIa } from "./handler.ts";

const URL_ = Deno.env.get("SUPABASE_URL");
const ANON = Deno.env.get("SUPABASE_ANON_KEY");
const SERVICE = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY");
const SEM_SESSAO = { auth: { persistSession: false, autoRefreshToken: false } };
const admin = URL_ && SERVICE ? createClient(URL_, SERVICE, SEM_SESSAO) : null;
const MAX_BYTES = 2_000;
const MODELO_PADRAO = "claude-opus-5-5";
/** Modelos que aceitam o "plano B" do servidor (outro modelo responde se este recusar). */
const COM_RESERVA = new Set(["claude-opus-5-5", "claude-opus-5", "claude-fable-5-2", "claude-fable-5-1"]);
const modeloOk = (m: unknown): m is string => typeof m === "string" && /^claude-[a-z0-9-]{3,60}$/.test(m);
const chaveOk = (c: unknown): c is string => typeof c === "string" && /^[A-Za-z0-9_-]{20,260}$/.test(c);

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

/** A chave e o modelo do Super Admin, guardados 60 s (5 s se a leitura falhou). */
let guardada: { ate: number; chave: string | null; modelo: string } | null = null;
async function configuracao(): Promise<{ chave: string | null; modelo: string }> {
  if (guardada && Date.now() < guardada.ate) return guardada;
  let chave: string | null = null;
  let modelo = MODELO_PADRAO;
  let falhou = false;
  if (admin) {
    const { data, error } = await admin.rpc("config_ia_servico");
    if (error) {
      falhou = true;
      console.error("setup-engenheiro: configuração da IA indisponível");
    } else if (data && typeof data === "object") {
      const d = data as { chave?: unknown; modelo?: unknown };
      if (chaveOk(d.chave)) chave = d.chave;
      if (modeloOk(d.modelo)) modelo = d.modelo;
    }
  }
  guardada = { ate: Date.now() + (falhou ? 5_000 : 60_000), chave, modelo };
  return guardada;
}

let cliente: { chave: string; c: Anthropic } | null = null;

async function perguntar(sistema: string, mensagem: string, esquema: Record<string, unknown>): Promise<RespostaIa> {
  const { chave, modelo } = await configuracao();
  if (!chave) return { ok: false, erro: "configurar" };
  if (cliente?.chave !== chave) cliente = { chave, c: new Anthropic({ apiKey: chave, timeout: 50_000, maxRetries: 0 }) };
  const api = cliente.c;
  const pedir = (comReserva: boolean) =>
    api.beta.messages.create({
      model: modelo,
      max_tokens: 8000,
      system: sistema,
      messages: [{ role: "user", content: mensagem }],
      // Análise de uma sessão inteira: esforço médio (o padrão do Opus 5.5, dito explicitamente).
      output_config: { effort: "medium", format: { type: "json_schema", schema: esquema } },
      ...(comReserva ? { betas: ["server-side-fallback-2026-07-01"], fallbacks: "default" as const } : {}),
    });
  try {
    let resposta;
    try {
      resposta = await pedir(COM_RESERVA.has(modelo));
    } catch (e) {
      // Se o plano B (beta) for recusado, tenta uma vez sem ele.
      const doPlanoB = e instanceof Anthropic.BadRequestError && /fallback|beta/i.test(e.message);
      if (!doPlanoB || !COM_RESERVA.has(modelo)) throw e;
      console.error("setup-engenheiro: pedido recusado com reserva; sem reserva");
      resposta = await pedir(false);
    }
    if (resposta.stop_reason !== "end_turn") {
      console.error("setup-engenheiro: resposta incompleta", resposta.stop_reason);
      return { ok: false, erro: "falhou" };
    }
    const texto = resposta.content.flatMap((b) => (b.type === "text" ? [b.text] : [])).join("");
    let dados: unknown = null;
    try {
      dados = JSON.parse(texto);
    } catch {
      dados = null;
    }
    return { ok: true, dados, modelo: modeloOk(resposta.model) ? resposta.model : modelo };
  } catch (e) {
    if (e instanceof Anthropic.AuthenticationError) {
      console.error("setup-engenheiro: chave da Anthropic recusada");
      guardada = null; // ler outra vez: a chave pode ter mudado no painel
      return { ok: false, erro: "configurar" };
    }
    console.error("setup-engenheiro: falhou", e instanceof Anthropic.APIError ? e.status : e instanceof Error ? e.name : "erro");
    return { ok: false, erro: "falhou" };
  }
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
  const bd = (error: { code?: string } | null) => {
    if (error) throw new Error(error.code ?? "bd");
  };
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
      async pedir(user) {
        const { data, error } = await admin.rpc("pedir_setup_engenheiro", { p_user: user });
        if (error?.code === "LR429") return "limite";
        bd(error);
        return data === "ok" ? "ok" : "plano";
      },
      async iaPronta() {
        return (await configuracao()).chave !== null;
      },
      async gastar(user) {
        const { error } = await admin.rpc("gastar_setup_engenheiro", { p_user: user });
        if (error?.code === "LR429") return "limite";
        bd(error);
        return "ok";
      },
      async dados(user, session) {
        const { data, error } = await admin.rpc("dados_setup_engenheiro", { p_user: user, p_session: session });
        bd(error);
        if (!data || typeof data !== "object" || Array.isArray(data)) return null;
        const d = data as Record<string, unknown>;
        return {
          jogo: String(d.jogo ?? ""),
          ano_regras: Number(d.ano_regras),
          pista: String(d.pista ?? ""),
          carro: String(d.carro ?? ""),
          tipo_sessao: String(d.tipo_sessao ?? ""),
          condicoes: d.condicoes ?? {},
          voltas: d.voltas ?? [],
          curvas: d.curvas ?? [],
          setup: d.setup ?? null,
          volta_do_setup: typeof d.volta_do_setup === "number" ? d.volta_do_setup : null,
        };
      },
      async observados(jogo, carro, ano) {
        const { data, error } = await admin.rpc("valores_setup_observados", { p_jogo: jogo, p_carro: carro, p_ano: ano });
        bd(error);
        return data ?? [];
      },
      ia: perguntar,
      async nomeLingua(codigo) {
        // Só línguas abertas (beta ou ativa) do registo; o nome vai para as instruções à IA:
        // sem caracteres de controlo e curto (escrito pelo Super Admin, já limpo ao criar).
        const { data, error } = await admin.from("linguas").select("nome").eq("codigo", codigo)
          .in("estado", ["beta", "ativa"]).maybeSingle();
        bd(error);
        const nome = (data as { nome?: unknown } | null)?.nome;
        // deno-lint-ignore no-control-regex
        return typeof nome === "string" && nome.trim() ? nome.replace(/[\u0000-\u001f\u007f]/g, "").trim().slice(0, 60) : null;
      },
      async guardar(user, session, resposta, modelo) {
        const { data, error } = await admin.rpc("guardar_sugestao_setup", {
          p_user: user,
          p_session: session,
          p_resposta: resposta,
          p_modelo: modelo,
        });
        bd(error);
        return data === true;
      },
    });
    return json(r.status, r.body);
  } catch (e) {
    console.error("setup-engenheiro: falhou", e instanceof Error ? e.message : "erro");
    return json(503, { ok: false, erro: "tenta mais tarde" });
  }
});
