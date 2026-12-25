"use server";

import { redirect } from "next/navigation";
import { HTML_LANG, hasLocale } from "@/i18n/config";
import { enviarLink, type EstadoLink } from "@/lib/link-entrada";
import { linguasDisponiveis } from "@/lib/linguas";
import { ondeEntrar, sessaoVerificada } from "@/lib/segundo-passo";
import { supabaseServidor } from "@/lib/supabase";
import { VERSAO_LEGAL } from "@/legal/tipos";
import { codigoConvite } from "@/lib/convites";
import { seguinteOpcional } from "@/lib/seguinte";

/** Passo 1: link para criar a conta (ou entrar, se já existir). */
export async function pedirRegisto(_antes: EstadoLink, dados: FormData): Promise<EstadoLink> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) return { estado: "erro" };
  // Com convite, o link do e-mail volta à página do convite (o código segue no caminho).
  // Com `seguinte` (ex.: convite para a beta), volta lá; sem perfil, essa página manda acabar
  // o registo e voltar.
  const convite = codigoConvite(dados.get("convite"));
  const seguinte = seguinteOpcional(lang, String(dados.get("seguinte") ?? ""));
  return enviarLink(lang, String(dados.get("email") ?? ""),
    convite ? `/${lang}/registo/${convite}` : seguinte ?? `/${lang}/registo`, true, dados.get("cf-turnstile-response"));
}

export type EstadoRegisto = {
  erro?: "campo" | "morada" | "nome" | "jaRegistado" | "lingua" | "muitas" | "pais" | "sessao" | "idade" | "termos" | "erro";
  campo?: string;
  motivo?: string;
  /** O que o piloto escreveu, para o formulário não se apagar num erro. */
  valores?: Record<string, string>;
};

const CAMPOS = [
  "nome", "apelido", "data_nascimento", "nome_publico", "rua", "numero", "complemento",
  "codigo_postal", "localidade", "regiao", "pais",
] as const;

const campo = (d: FormData, k: string, max: number) => String(d.get(k) ?? "").slice(0, max);

/** Passo 2: perfil e morada. Quem valida e grava é a função `registo` do servidor (morada
 *  confirmada na ViaCEP/Photon, país aberto, nome público único); aqui só se encaminha. */
export async function registar(_antes: EstadoRegisto, dados: FormData): Promise<EstadoRegisto> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) return { erro: "erro" };
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  const supabase = await supabaseServidor();
  if (!url || !anon || !supabase) return { erro: "erro" };
  const s = await sessaoVerificada(supabase);
  if (s?.falta) redirect(ondeEntrar(lang, s, `/${lang}/registo`));
  const token = s?.token;
  const valores = Object.fromEntries(CAMPOS.map((k) => [k, campo(dados, k, 200)]));
  const falha = (e: Omit<EstadoRegisto, "valores">): EstadoRegisto => ({ ...e, valores });
  if (!token) return falha({ erro: "sessao" });
  // Sem aceitar os Termos e a Política de Privacidade não há conta.
  if (dados.get("aceito") !== "1") return falha({ erro: "termos" });
  // Numa língua em preparação não se cria conta (a função `registo` e a base de dados também
  // a recusam).
  if (!(await linguasDisponiveis()).codigos.has(HTML_LANG[lang])) return falha({ erro: "lingua" });
  const corpo = {
    perfil: {
      nome: campo(dados, "nome", 200),
      apelido: campo(dados, "apelido", 200),
      data_nascimento: campo(dados, "data_nascimento", 20),
      nome_publico: campo(dados, "nome_publico", 60),
      lingua: HTML_LANG[lang],
    },
    morada: {
      rua: campo(dados, "rua", 400),
      numero: campo(dados, "numero", 60),
      complemento: campo(dados, "complemento", 200),
      codigo_postal: campo(dados, "codigo_postal", 40),
      localidade: campo(dados, "localidade", 200),
      regiao: campo(dados, "regiao", 200),
      pais: campo(dados, "pais", 2).toUpperCase(),
    },
  };
  let r: Response;
  let j: { ok?: boolean; erro?: unknown } | null;
  try {
    r = await fetch(`${url}/functions/v1/registo`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify(corpo),
      signal: AbortSignal.timeout(20_000),
      cache: "no-store",
    });
    j = (await r.json().catch(() => null)) as typeof j;
  } catch {
    return falha({ erro: "erro" });
  }
  if (r.ok && j?.ok) {
    // Guardar a versão e a data aceites. Se falhar, o painel pede a aceitação na entrada.
    const { error: eTermos } = await supabase.rpc("aceitar_termos", { p_versao: VERSAO_LEGAL });
    if (eTermos) console.error("registo: aceitação dos termos não guardada", eTermos.code);
    // Quem convidou (se veio por um convite). Falhar aqui não impede a conta.
    const convite = codigoConvite(dados.get("convite"));
    if (convite) {
      const { error: eConvite } = await supabase.rpc("registar_convite", { p_codigo: convite });
      if (eConvite) console.error("registo: convite não registado", eConvite.code);
    }
    redirect(seguinteOpcional(lang, String(dados.get("seguinte") ?? "")) ?? `/${lang}/conta/sessoes`);
  }
  const e = typeof j?.erro === "string" ? j.erro : "";
  // A função responde em português; aqui passa a mensagem da língua do site.
  if (r.status === 401) return falha({ erro: "sessao" });
  if (r.status === 429) return falha({ erro: "muitas" });
  if (e === "campo inválido: lingua") return falha({ erro: "lingua" });
  if (e.startsWith("campo inválido: ")) return falha({ erro: "campo", campo: e.slice("campo inválido: ".length, 40) });
  if (e.includes("nome público")) return falha({ erro: "nome" });
  if (e === "idade mínima") return falha({ erro: "idade" });
  if (e.includes("já está registada")) return falha({ erro: "jaRegistado" });
  if (e.includes("disponíveis nesse país") || e.includes("país não disponível")) return falha({ erro: "pais" });
  if (e.includes("valor impossível") || e === "pedido inválido") return falha({ erro: "erro" });
  if (r.status === 400) return falha({ erro: "morada", motivo: e.slice(0, 120) });
  return falha({ erro: "erro" });
}
