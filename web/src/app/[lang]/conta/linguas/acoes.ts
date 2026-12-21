"use server";

import { redirect } from "next/navigation";
import { hasLocale, type Locale } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";
import { linguasDisponiveis } from "@/lib/linguas";
import { lerPedidoOuExiste } from "@/lib/linguas-pedidas";

function base(l: FormDataEntryValue | null): { lang: Locale; url: string } {
  const s = String(l ?? "");
  const lang = hasLocale(s) ? s : "pt";
  return { lang, url: `/${lang}/conta/linguas` };
}

/** Pede uma língua (um voto por língua e país; a RLS só deixa escrever as do próprio). */
export async function pedirLingua(dados: FormData): Promise<void> {
  const { lang, url } = base(dados.get("lang"));
  const conta = await exigirConta(lang, url);
  const { codigos } = await linguasDisponiveis();
  const p = lerPedidoOuExiste(dados.get("lingua"), dados.get("pais"), dados.get("comentario"), codigos);
  if (p === "existe") redirect(`${url}?erro=existe`);
  if (!conta || !p) redirect(`${url}?erro=invalido`);
  const { error } = await conta.supabase.from("language_requests").insert(p);
  if (error?.code === "23505") redirect(`${url}?erro=repetido`);
  // A base de dados volta a confirmar que a língua ainda não existe (estado de agora).
  if (error?.message?.includes("lingua_existe")) redirect(`${url}?erro=existe`);
  if (error?.code === "23514") redirect(`${url}?erro=limite`);
  redirect(`${url}?${error ? "erro=erro" : "ok=1"}`);
}

/** Retira um pedido do próprio. */
export async function retirarLingua(dados: FormData): Promise<void> {
  const { lang, url } = base(dados.get("lang"));
  const conta = await exigirConta(lang, url);
  const id = Number(dados.get("id"));
  if (!conta || !Number.isSafeInteger(id) || id <= 0) redirect(`${url}?erro=invalido`);
  const { error } = await conta.supabase.from("language_requests").delete().eq("id", id).eq("user_id", conta.user.id);
  redirect(`${url}${error ? "?erro=erro" : ""}`);
}
