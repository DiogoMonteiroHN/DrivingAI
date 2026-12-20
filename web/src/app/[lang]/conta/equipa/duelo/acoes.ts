"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";
import { idValido } from "@/lib/equipa";

/** Liga ou desliga "partilhar as minhas voltas no duelo" nesta equipa. A função da base de
 *  dados só aceita um membro atual e só muda a linha de quem pede. */
export async function mudarPartilhaDuelo(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const equipa = idValido(dados.get("equipa"));
  const partilhar = dados.get("partilhar") === "sim";
  const aqui = `/${lang}/conta/equipa/duelo${equipa ? `?equipa=${equipa}` : ""}`;
  const conta = await exigirConta(lang, aqui);
  if (!conta || !equipa) redirect(`${aqui}${equipa ? "&" : "?"}erro=1`);
  const { error } = await conta.supabase.rpc("duelo_mudar_partilha", { team: equipa, partilhar });
  redirect(`${aqui}&${error ? "erro=1" : "guardado=1"}`);
}
