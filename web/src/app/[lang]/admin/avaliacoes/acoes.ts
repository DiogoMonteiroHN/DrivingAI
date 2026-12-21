"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
// A data do consentimento tal como a lista a mostrou (prende a revisão a essa versão).
const DATA = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,6})?(Z|[+-]\d{2}:\d{2})$/;

/** Publicar ou não publicar no site a versão que o Super Admin leu (com o nome público que
 *  viu). Se o piloto mudou a avaliação ou o nome, ou tirou a autorização entretanto, não faz nada (volta a aparecer na lista para rever). */
export async function reverAvaliacao(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const supabase = await exigirSuperAdmin();
  const user = String(dados.get("user") ?? "");
  const versao = String(dados.get("versao") ?? "");
  const nome = String(dados.get("nome") ?? "");
  const publicar = dados.get("publicar");
  if (!UUID.test(user) || !DATA.test(versao) || !/^[A-Za-z0-9_.-]{3,24}$/.test(nome) || (publicar !== "1" && publicar !== "0")) {
    redirect(`/${lang}/admin/avaliacoes?erro=dados#site`);
  }
  const { data, error } = await supabase.rpc("rever_avaliacao", { p_user: user, p_consentimento: versao, p_nome: nome, p_publicar: publicar === "1" });
  if (error) redirect(`/${lang}/admin/avaliacoes?erro=geral#site`);
  redirect(`/${lang}/admin/avaliacoes?${data === true ? "ok=1" : "erro=mudou"}#site`);
}
