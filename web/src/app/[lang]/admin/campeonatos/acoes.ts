"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { lerRegiao, validarCampeonato, validarRonda } from "@/lib/campeonatos";
import { NIVEIS } from "@/lib/licenca";

const ler = (dados: FormData) => {
  const l = String(dados.get("lang") ?? "");
  const id = Number(dados.get("campeonato"));
  return { base: `/${hasLocale(l) ? l : "pt"}/admin/campeonatos`, id: Number.isSafeInteger(id) && id > 0 ? id : null };
};
const campos = (dados: FormData, ks: string[]) => Object.fromEntries(ks.map((k) => [k, dados.get(k)]));

/** Cria um campeonato (sem rondas: juntam-se a seguir). A base de dados volta a confirmar o
 *  Super Admin com 2FA e os países. */
export async function criarCampeonato(dados: FormData): Promise<void> {
  const { base } = ler(dados);
  const supabase = await exigirSuperAdmin();
  const r = validarCampeonato(campos(dados, ["nome", "jogo", "carro", "paises", "nivel", "seguranca_minima", "pontos", "pilotos_por_pais"]), NIVEIS);
  if (!r.ok) redirect(`${base}?erro=${r.campo}`);
  const v = r.valores;
  // Com região: campeonato regional (um país e uma região da lista; a base de dados confirma).
  const regiao = lerRegiao(dados.get("regiao"), v.paises);
  if (regiao === "erro") redirect(`${base}?erro=regiao`);
  const { data, error } = regiao
    ? await supabase.rpc("criar_campeonato_regional", {
      p_nome: v.nome, p_jogo: v.jogo, p_carro: v.carro, p_pais: regiao.pais, p_regiao: regiao.codigo,
      p_nivel: v.nivel, p_seguranca_minima: v.seguranca_minima, p_pontos: v.pontos,
    })
    : await supabase.rpc("criar_campeonato", {
      p_nome: v.nome, p_jogo: v.jogo, p_carro: v.carro, p_paises: v.paises, p_nivel: v.nivel,
      p_seguranca_minima: v.seguranca_minima, p_pontos: v.pontos, p_pilotos_por_pais: v.pilotos_por_pais,
    });
  if (error || typeof data !== "number") redirect(`${base}?erro=guardar`);
  redirect(`${base}?id=${data}&ok=criado`);
}

/** Junta ou muda uma ronda (só antes de o campeonato começar). */
export async function definirRonda(dados: FormData): Promise<void> {
  const { base, id } = ler(dados);
  if (id === null) redirect(base);
  const supabase = await exigirSuperAdmin();
  const r = validarRonda(campos(dados, ["numero", "pista", "condicao", "inicio", "fim", "tempo_minimo"]), new Date());
  if (!r.ok) redirect(`${base}?id=${id}&erro=${r.campo}`);
  const v = r.valores;
  const { error } = await supabase.rpc("definir_ronda_campeonato", {
    p_id: id, p_numero: v.numero, p_pista: v.pista, p_condicao: v.condicao,
    p_inicio: v.inicio.toISOString(), p_fim: v.fim.toISOString(), p_tempo_minimo_ms: v.tempo_minimo_ms,
  });
  redirect(`${base}?id=${id}&${error ? "erro=guardar" : "ok=ronda"}`);
}

export async function apagarRonda(dados: FormData): Promise<void> {
  const { base, id } = ler(dados);
  if (id === null) redirect(base);
  const supabase = await exigirSuperAdmin();
  const numero = Number(dados.get("numero"));
  if (!Number.isInteger(numero) || numero < 1 || numero > 50) redirect(`${base}?id=${id}&erro=numero`);
  const { data, error } = await supabase.rpc("apagar_ronda_campeonato", { p_id: id, p_numero: numero });
  redirect(`${base}?id=${id}&${error || data !== true ? "erro=apagar" : "ok=apagada"}`);
}

export async function apagarCampeonato(dados: FormData): Promise<void> {
  const { base, id } = ler(dados);
  if (id === null) redirect(base);
  const supabase = await exigirSuperAdmin();
  const { data, error } = await supabase.rpc("apagar_campeonato", { p_id: id });
  redirect(error || data !== true ? `${base}?id=${id}&erro=apagar` : `${base}?ok=apagado`);
}

/** Fecha já as rondas acabadas (o que o pg_cron faz a cada 15 minutos). */
export async function fecharRondas(dados: FormData): Promise<void> {
  const { base } = ler(dados);
  const supabase = await exigirSuperAdmin();
  const { error } = await supabase.rpc("fechar_rondas_campeonato_admin");
  redirect(error ? `${base}?erro=fechar` : `${base}?ok=fechadas`);
}
