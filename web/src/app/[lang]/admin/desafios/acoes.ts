"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { eSegunda, validarDesafio } from "@/lib/desafio-semanal";

const caminho = (dados: FormData) => {
  const l = String(dados.get("lang") ?? "");
  return `/${hasLocale(l) ? l : "pt"}/admin/desafios`;
};

/** Cria ou muda o desafio de uma semana que ainda não começou (a base de dados volta a
 *  confirmar o Super Admin com 2FA e que a semana é futura). */
export async function definirDesafio(dados: FormData): Promise<void> {
  const aqui = caminho(dados);
  const supabase = await exigirSuperAdmin();
  const r = validarDesafio(Object.fromEntries(
    ["semana", "jogo", "pista", "carro", "condicao", "tempo_minimo"].map((k) => [k, dados.get(k)]),
  ), new Date());
  if (!r.ok) redirect(`${aqui}?erro=${r.campo}`);
  const v = r.valores;
  const { error } = await supabase.rpc("definir_desafio_semanal", {
    p_semana: v.semana, p_jogo: v.jogo, p_pista: v.pista, p_carro: v.carro,
    p_condicao: v.condicao, p_tempo_minimo_ms: v.tempo_minimo_ms,
  });
  redirect(error ? `${aqui}?erro=guardar` : `${aqui}?ok=guardado`);
}

/** Apaga o desafio de uma semana que ainda não começou. */
export async function apagarDesafio(dados: FormData): Promise<void> {
  const aqui = caminho(dados);
  const supabase = await exigirSuperAdmin();
  const semana = dados.get("semana");
  if (!eSegunda(semana)) redirect(`${aqui}?erro=semana`);
  const { error } = await supabase.rpc("apagar_desafio_semanal", { p_semana: semana });
  redirect(error ? `${aqui}?erro=apagar` : `${aqui}?ok=apagado`);
}
