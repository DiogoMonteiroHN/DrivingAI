"use server";

import { redirect } from "next/navigation";
import { DEFAULT_LOCALE, hasLocale } from "@/i18n/config";
import { supabaseServidor } from "@/lib/supabase";

/** Sair da conta neste browser e voltar ao início do site. */
export async function sair(dados: FormData) {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : DEFAULT_LOCALE;
  const supabase = await supabaseServidor();
  if (supabase) await supabase.auth.signOut({ scope: "local" });
  redirect(`/${lang}`);
}

const MODULOS_VALIDOS = new Set(["sessoes", "licenca", "equipa", "pcs", "admin"]);

/** Ao abrir um módulo: zera o contador dele no Hub e dá por lidos os avisos desse módulo. */
export async function marcarModuloVisto(modulo: string) {
  if (!MODULOS_VALIDOS.has(modulo)) return;
  const supabase = await supabaseServidor();
  if (!supabase) return;
  await supabase.rpc("marcar_modulo_visto", { p_modulo: modulo });
}

/** Ao abrir o sino: dá por lidos os avisos mostrados (só os do próprio; a função verifica). */
export async function marcarAvisosLidos(ids: number[]) {
  const limpos = Array.isArray(ids) ? ids.filter((n) => Number.isSafeInteger(n) && n > 0).slice(0, 50) : [];
  if (limpos.length === 0) return;
  const supabase = await supabaseServidor();
  if (!supabase) return;
  await supabase.rpc("marcar_avisos_lidos", { p_ids: limpos });
}
