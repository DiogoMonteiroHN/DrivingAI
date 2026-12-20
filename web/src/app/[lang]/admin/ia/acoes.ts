"use server";

import { revalidatePath } from "next/cache";
import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { MODELOS_DEBRIEF } from "@/lib/debrief-modelos";

function voltar(lang: string, q: string): never {
  redirect(`/${hasLocale(lang) ? lang : "pt"}/admin/ia?${q}`);
}

/** A chave vai para o Vault (pela base de dados, que volta a confirmar o Super Admin com
 *  2FA). Nunca se mostra nem se guarda noutro lado. */
export async function definirChaveAnthropic(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  const chave = String(dados.get("chave") ?? "").trim();
  if (!/^sk-ant-[A-Za-z0-9_-]{20,250}$/.test(chave)) voltar(lang, "erro=chave");
  const { error } = await supabase.rpc("definir_chave_anthropic", { p_chave: chave });
  voltar(lang, error ? "erro=chave" : "ok=chave");
}

export async function definirModeloDebrief(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  const modelo = String(dados.get("modelo") ?? "");
  if (!(MODELOS_DEBRIEF as readonly string[]).includes(modelo)) voltar(lang, "erro=modelo");
  const { error } = await supabase.rpc("definir_modelo_debrief", { p_modelo: modelo });
  voltar(lang, error ? "erro=modelo" : "ok=modelo");
}

export type EstadoToken = { token?: string; erro?: "confirmar" | "falhou" };

/** Gera um código do servidor novo e devolve-o só nesta resposta (nunca no endereço). Se já
 *  havia um, só com a confirmação marcada (o atual deixa logo de valer na Vercel). */
export async function gerarTokenDebrief(_antes: EstadoToken, dados: FormData): Promise<EstadoToken> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  // Se já existe código (lido na base de dados, não no formulário), só com a confirmação.
  const { data: atual } = await supabase.from("debrief_config").select("token_em").maybeSingle();
  if ((atual as { token_em: string | null } | null)?.token_em && dados.get("confirmo") !== "1") return { erro: "confirmar" };
  const { data, error } = await supabase.rpc("gerar_token_debrief");
  if (error || typeof data !== "string" || !/^[0-9a-f]{64}$/.test(data)) return { erro: "falhou" };
  if (hasLocale(lang)) revalidatePath(`/${lang}/admin/ia`);
  return { token: data };
}
