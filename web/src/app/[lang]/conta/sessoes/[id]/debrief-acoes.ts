"use server";

import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import {
  contextoSessao, conversaParaModelo, type Decisao, type DecisaoAnterior, instrucoes, LINGUA_DO_SITE, limparTexto,
  MAX_PILOTO, type Mensagem, type SessaoDebrief,
} from "@/lib/debrief";
import { lerDebrief } from "@/lib/debrief-dados";
import { lerAnuladas } from "@/lib/anulada-dados";
import { iaConfigurada, perguntarEngenheiro } from "@/lib/debrief-ia";
import { grelhaMicrosetores } from "@/lib/microsetores";
import { rotuloPista } from "@/lib/pistas";
import { estadoProgramas, programasParaEngenheiro } from "@/lib/programas";
import { programasDaBase, sessoesParaProgramas } from "@/lib/programas-dados";

export type EstadoDebrief = {
  mensagens: Mensagem[];
  decisoes: Decisao[];
  erro?: "vazio" | "plano" | "cheio" | "limite" | "configurar" | "falhou";
  /** O texto que o piloto escreveu, para não se perder quando dá erro. */
  rascunho?: string;
};

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const ABERTURA = "Start the debrief of this session.";

/** Uma volta da conversa: sem texto começa o debrief; com texto responde ao piloto. */
export async function falarComEngenheiro(anterior: EstadoDebrief, dados: FormData): Promise<EstadoDebrief> {
  const lang = String(dados.get("lang") ?? "");
  const sessao = String(dados.get("sessao") ?? "").toLowerCase();
  const bruto = String(dados.get("texto") ?? "");
  const falha = (erro: EstadoDebrief["erro"]): EstadoDebrief => ({ ...anterior, erro, rascunho: bruto.slice(0, MAX_PILOTO) });
  if (!hasLocale(lang) || !UUID.test(sessao)) return falha("falhou");
  const conta = await exigirConta(lang, `/${lang}/conta/sessoes/${sessao}`);
  if (!conta) return falha("falhou");
  const { supabase, user } = conta;

  const { data: s, error } = await supabase
    .from("sessions")
    .select("jogo, pista, carro, tipo_sessao, condicoes, created_at, laps(numero, tempo_ms, valida, s1_ms, s2_ms, s3_ms, microsetores_ms, mapa, corner_metrics(curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms))")
    .eq("id", sessao)
    .eq("user_id", user.id)
    .maybeSingle();
  const atual = await lerDebrief(supabase, sessao);
  if (error || !s || !atual) return falha("falhou");

  const piloto = bruto.trim() === "" ? null : limparTexto(bruto, MAX_PILOTO);
  if (bruto.trim() !== "" && !piloto) return falha("vazio");
  // Começar só uma vez; depois é sempre preciso texto.
  if (piloto === null && atual.mensagens.length > 0) return { ...atual, erro: "vazio" };
  if (!(await iaConfigurada())) return { ...atual, erro: "configurar", rascunho: piloto ?? undefined };

  const { data: pedido, error: ePedido } = await supabase.rpc("pedir_debrief", { p_sessao: sessao });
  if (ePedido) return { ...atual, erro: ePedido.code === "LR429" ? "limite" : "falhou", rascunho: piloto ?? undefined };
  if (pedido === "plano" || pedido === "cheio") return { ...atual, erro: pedido, rascunho: piloto ?? undefined };
  if (pedido !== "ok") return { ...atual, erro: "falhou", rascunho: piloto ?? undefined };

  // Memória: decisões de debriefs anteriores na mesma pista e carro (outras sessões), e os
  // programas de treino (3.4: o engenheiro sugere-os pelo nome e sabe quais estão feitos).
  // As duas leituras ao mesmo tempo.
  const sd = s as unknown as SessaoDebrief;
  const [anuladas, { data: anteriores }, sessoesProg, daBase, dic] = await Promise.all([
    lerAnuladas(supabase, sessao),
    supabase
      .from("debrief_decisoes")
      .select("tipo, texto, created_at, sessions!inner(jogo, pista, carro, condicoes)")
      .eq("sessions.jogo", sd.jogo)
      .eq("sessions.pista", sd.pista)
      .eq("sessions.carro", sd.carro)
      .neq("session_id", sessao)
      .order("created_at", { ascending: false })
      .limit(10),
    sessoesParaProgramas(supabase, user.id),
    programasDaBase(supabase),
    getDictionary(lang),
  ]);
  const fmtData = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "short", timeZone: FUSO[lang] });
  const programas = sessoesProg
    ? `\n\nTraining programmes (names in the driver's language; suggest them by these exact names for a training decision):\n${programasParaEngenheiro(
      estadoProgramas(sessoesProg, grelhaMicrosetores, daBase),
      dic.conta.treino.programas,
      (iso) => fmtData.format(new Date(iso)),
    )}`
    : "";

  sd.laps = sd.laps.map((v) => ({ ...v, anulada_m: anuladas.get(v.numero) ?? null }));
  const lingua = LINGUA_DO_SITE[lang];
  const sistema = `${instrucoes(lingua)}\n\nSession data:\n${contextoSessao(
    sd,
    rotuloPista(sd.pista, "track id {id} (name unknown)", "en", sd.jogo),
    ((anteriores ?? []) as unknown as (DecisaoAnterior & { sessions: { condicoes: unknown } })[])
      .map((d) => ({ tipo: d.tipo, texto: d.texto, created_at: d.created_at, condicoes: d.sessions.condicoes })),
    grelhaMicrosetores(sd.laps),
  )}${programas}`;
  const ia = await perguntarEngenheiro(sistema, conversaParaModelo(atual.mensagens, piloto, ABERTURA));
  if (!ia.ok) return { ...atual, erro: ia.erro, rascunho: piloto ?? undefined };

  const { error: eGuardar } = await supabase.rpc("guardar_debrief", {
    p_sessao: sessao,
    p_piloto: piloto,
    p_engenheiro: ia.r.resposta,
    p_decisoes: ia.r.decisoes,
  });
  if (eGuardar) {
    // P0001: outro separador já começou o debrief ou encheu a conversa entretanto.
    const agora = eGuardar.code === "P0001" ? await lerDebrief(supabase, sessao) : null;
    if (agora) return piloto === null ? agora : { ...agora, erro: "cheio", rascunho: piloto };
    return { ...atual, erro: "falhou", rascunho: piloto ?? undefined };
  }
  const depois = await lerDebrief(supabase, sessao);
  return depois ?? { ...atual, erro: "falhou" };
}
