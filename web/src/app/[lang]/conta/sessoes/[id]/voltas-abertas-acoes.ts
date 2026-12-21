"use server";

import { redirect } from "next/navigation";
import { hasLocale, type Locale } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** Abre ou fecha uma volta para estudar (2.8). Só o dono (RLS: "voltas: o próprio muda");
 *  a base de dados só abre voltas válidas, com tempo e com a telemetria enviada (VA001). */
export async function mudarVoltaAberta(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang: Locale = hasLocale(l) ? l : "pt";
  const sessao = String(dados.get("sessao") ?? "").toLowerCase();
  const volta = String(dados.get("volta") ?? "").toLowerCase();
  const abrir = dados.get("abrir") === "sim";
  if (!UUID.test(sessao) || !UUID.test(volta)) redirect(`/${lang}/conta/sessoes`);
  const aqui = `/${lang}/conta/sessoes/${sessao}`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=abrir#abrir`);
  const { data, error } = await conta.supabase
    .from("laps")
    .update({ partilhada: abrir })
    .eq("id", volta)
    .eq("session_id", sessao)
    .eq("user_id", conta.user.id)
    .select("id");
  if (error || !data || data.length !== 1) redirect(`${aqui}?erro=abrir#abrir`);
  redirect(`${aqui}?aberta=${abrir ? "1" : "0"}#abrir`);
}
