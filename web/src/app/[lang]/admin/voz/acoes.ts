"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { LINGUAS_VOZ } from "@/lib/voz-admin";

const VOZ = /^[A-Za-z0-9]{8,64}$/;
const MODELO = /^[a-z0-9_]{3,64}$/;

function voltar(lang: string, q: string): never {
  redirect(`/${hasLocale(lang) ? lang : "pt"}/admin/voz?${q}`);
}

/** A chave vai para o Vault (pela base de dados, que volta a confirmar o Super Admin com
 *  2FA). Nunca se mostra nem se guarda noutro lado. */
export async function definirChave(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  const chave = String(dados.get("chave") ?? "").trim();
  if (!/^[A-Za-z0-9_-]{20,200}$/.test(chave)) voltar(lang, "erro=chave");
  const { error } = await supabase.rpc("definir_chave_elevenlabs", { p_chave: chave });
  voltar(lang, error ? "erro=chave" : "ok=chave");
}

export async function definirModelo(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  const modelo = String(dados.get("modelo") ?? "");
  if (!MODELO.test(modelo)) voltar(lang, "erro=modelo");
  const { error } = await supabase.rpc("definir_modelo_voz", { p_modelo: modelo });
  voltar(lang, error ? "erro=modelo" : "ok=modelo");
}

export async function definirVoz(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  const lingua = String(dados.get("lingua") ?? "");
  const [voz, ...resto] = String(dados.get("voz") ?? "").split("|");
  // deno-lint-ignore no-control-regex
  const nome = resto.join("|").replace(/[\u0000-\u001f\u007f]/g, " ").trim().slice(0, 100);
  if (!(LINGUAS_VOZ as readonly string[]).includes(lingua) || !VOZ.test(voz ?? "")) voltar(lang, "erro=voz");
  const { error } = await supabase.rpc("definir_voz_lingua", { p_lingua: lingua, p_voz: voz, p_nome: nome });
  voltar(lang, error ? "erro=voz" : `ok=voz-${lingua}`);
}
