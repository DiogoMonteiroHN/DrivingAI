import "server-only";
import { cache } from "react";
import { lerNovidades, SEM_NOVIDADES } from "@/lib/novidades";
import { supabaseServidor } from "@/lib/supabase";

/** Quem está e as suas novidades, uma vez por pedido (o layout e o Hub partilham). */
export const pessoaDoPedido = cache(async () => {
  const supabase = await supabaseServidor();
  if (!supabase) return null;
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return null;
  const [{ data }, nov, pl] = await Promise.all([
    supabase.from("profiles").select("nome").eq("id", u.user.id).maybeSingle(),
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
