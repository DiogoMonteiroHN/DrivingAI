import "server-only";
import { cache } from "react";
import { sessaoCompleta } from "@/lib/conta";
import { lerNovidades, SEM_NOVIDADES } from "@/lib/novidades";

/** Quem está e as suas novidades, uma vez por pedido (o layout e o Hub partilham). Sem o segundo
 *  passo, a quem o tem: ninguém (a moldura desenha-se antes de a página mandar fazê-lo). */
export const pessoaDoPedido = cache(async () => {
  const s = await sessaoCompleta();
  if (!s) return null;
  const { supabase, user } = s;
  const [{ data }, nov, pl] = await Promise.all([
    supabase.from("profiles").select("nome").eq("id", user.id).maybeSingle(),
    supabase.rpc("minhas_novidades"),
    // O plano real (subscrição, lugar pago numa equipa ou beta), não só o da subscrição própria.
    supabase.rpc("meu_plano"),
  ]);
  return {
    nome: (data?.nome as string | undefined) ?? null,
    plano: !pl.error && typeof pl.data === "string" ? pl.data : null,
    // Sem a função (ou com erro), o painel funciona na mesma, só sem números.
    novidades: nov.error ? SEM_NOVIDADES : lerNovidades(nov.data),
  };
});
