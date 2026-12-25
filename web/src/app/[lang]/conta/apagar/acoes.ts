"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { erroApagar } from "@/lib/apagar-conta";
import { chamarApagarConta } from "@/lib/apagar-conta-pedido";
import { exigirConta } from "@/lib/conta";
import { supabaseServidor } from "@/lib/supabase";

/** Apaga a conta de quem tem a sessão (tudo na função `apagar-conta`). Depois, sai. */
export async function apagarConta(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const aqui = `/${lang}/conta/apagar`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=${erroApagar({ status: 503, corpo: null })}`);
  const confirmacao = String(dados.get("confirmacao") ?? "").slice(0, 80);
  const r = await chamarApagarConta(conta.supabase, confirmacao);
  if (r.status === 200 && r.corpo?.ok === true) {
    // O utilizador já não existe: só se limpam os cookies deste browser.
    const supabase = await supabaseServidor();
    if (supabase) await supabase.auth.signOut({ scope: "local" }).catch(() => undefined);
    redirect(`/${lang}/conta-apagada`);
  }
  redirect(`${aqui}?erro=${erroApagar(r)}`);
}
