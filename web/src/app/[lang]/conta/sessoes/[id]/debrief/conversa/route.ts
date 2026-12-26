import { NextResponse } from "next/server";
import { hasLocale, HTML_LANG, LOCALES, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { criarLimite } from "@/lib/avancado";
import { montarConversa } from "@/lib/chamada-valores";
import { sessaoCompleta } from "@/lib/conta";
import { type Deps, doProprioSite, type Resposta, responderGet, responderPost } from "@/lib/conversa-servidor";
import { lerSessaoDebrief, montarContexto } from "@/lib/debrief-contexto";
import { lerDebrief } from "@/lib/debrief-dados";
import { dependenciasContexto } from "@/lib/debrief-dependencias";
import { origemDoSite } from "@/lib/exportar";
import { supabaseConfigurado } from "@/lib/supabase";
import type { ClienteConfirmado } from "@/lib/supabase-cliente";
import { VERSAO_LEGAL } from "@/legal/tipos";

// Falar com o engenheiro, no debrief. GET: se pode falar agora ou, com `?chamada=`, a conversa
// desta sessão até aqui. POST: ligar, religar e fechar. O browser só escolhe a ação e a língua; o
// que o engenheiro sabe da sessão monta-se aqui, com a sessão do piloto (RLS). A lógica está em
// lib/conversa-servidor.ts e o que se diz em lib/chamada-valores.ts.

export const maxDuration = 60;

/** Quem olha para o ecrã não chega aqui; um programa a repetir pedidos sim. */
const LIMITE = { ler: criarLimite(120, 60_000), abrir: criarLimite(10, 60_000), fechar: criarLimite(60, 60_000) };

const responder = ({ status, corpo }: Resposta) => NextResponse.json(corpo, { status, headers: { "Cache-Control": "private, no-store" } });
const recusar = (status: number, erro: string) => responder({ status, corpo: { ok: false, erro } });

const doSite = (req: Request) => doProprioSite(req.headers, (o) => origemDoSite(o, req.url, process.env.SITE_URL));

function dependencias(): Deps {
  // Só existe depois de `piloto` confirmar a sessão (e o segundo passo de quem o tem), que é o que
  // responderGet e responderPost perguntam primeiro. Tudo o resto fala com este token, e só com ele.
  let supabase: ClienteConfirmado;
  return {
    async piloto() {
      if (!supabaseConfigurado()) return null;
      const s = await sessaoCompleta();
      if (!s) return "sessao";
      supabase = s.supabase;
      return { id: s.user.id, jwt: s.token };
    },
    async termos(piloto) {
      const { data, error } = await supabase.from("profiles").select("termos_versao").eq("id", piloto.id).maybeSingle();
      if (error) throw new Error("perfil");
      return data?.termos_versao === VERSAO_LEGAL;
    },
    async estado(chamada, lingua) {
      const { data, error } = await supabase.rpc("estado_chamada", { p_chamada: chamada, p_lingua: lingua });
      return { data, codigo: error ? error.code || "rede" : null };
    },
    async sessaoDe(chamada) {
      const { data, error } = await supabase.from("debrief_chamadas").select("session_id").eq("id", chamada).maybeSingle();
      return { data: data?.session_id ?? null, codigo: error ? error.code || "rede" : null };
    },
    async preparar(piloto, sessao, lingua) {
      const lang = LOCALES.find((l) => HTML_LANG[l] === lingua)!;
      const [s, debrief, dic, dep] = await Promise.all([
        lerSessaoDebrief(supabase, piloto.id, sessao), lerDebrief(supabase, sessao), getDictionary(lang), dependenciasContexto(supabase, piloto.id, lang),
      ]);
      if (!s || !debrief) return "falhou";
      return montarConversa({ sessao: s, contexto: await montarContexto(supabase, piloto.id, sessao, s, dep), ...debrief }, {
        ...dic.conta.sessoes.conversaDados, factos: dic.conta.sessoes.equipa.factos,
        compostos: { ...dic.conta.estilo.compostos, ...dic.conta.sessoes.equipa.compostos },
        campos: dic.biblioteca.nomesValores, lingua, sep: SEP_DECIMAL[lang],
      });
    },
    espera: (piloto, que) => LIMITE[que](piloto),
    env: process.env,
    pedir: fetch,
  };
}

/** Uma falha que não se previu (a base de dados sem resposta, por exemplo) não mostra nada de dentro. */
async function comRede(fazer: () => Promise<Resposta>) {
  try {
    return responder(await fazer());
  } catch (e) {
    console.error("conversa: falhou", e instanceof Error ? e.name : "erro");
    return recusar(502, "falhou");
  }
}

export async function GET(req: Request, ctx: RouteContext<"/[lang]/conta/sessoes/[id]/debrief/conversa">) {
  if (!doSite(req)) return recusar(403, "sem_permissao");
  const { lang, id } = await ctx.params;
  if (!hasLocale(lang)) return recusar(400, "pedido");
  const chamada = new URL(req.url).searchParams.get("chamada");
  return comRede(async () => responderGet(chamada, id.toLowerCase(), HTML_LANG[lang], dependencias()));
}

export async function POST(req: Request, ctx: RouteContext<"/[lang]/conta/sessoes/[id]/debrief/conversa">) {
  if (!doSite(req)) return recusar(403, "sem_permissao");
  const { lang, id } = await ctx.params;
  if (!hasLocale(lang)) return recusar(400, "pedido");
  return comRede(async () => responderPost(req, id.toLowerCase(), dependencias()));
}
