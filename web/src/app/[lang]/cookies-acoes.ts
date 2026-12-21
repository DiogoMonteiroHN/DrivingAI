"use server";

import { cookies, headers } from "next/headers";
import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { caminhoSeguro, COOKIE_CONSENTIMENTO, cookiesDosPixeis, idsDoAmbiente, VALIDADE_CONSENTIMENTO_S, valorConsentimento } from "@/lib/consentimento";

/** Guarda a escolha sobre os pixels (aceitar ou recusar, com o mesmo peso). Ao recusar, apaga
 *  os cookies que os pixels possam ter deixado neste domínio. */
export async function escolherCookies(dados: FormData): Promise<void> {
  const l = String(dados.get("lang") ?? "");
  const lang = hasLocale(l) ? l : "pt";
  const e = dados.get("escolha");
  const voltar = caminhoSeguro(lang, dados.get("voltar"));
  if (e !== "aceito" && e !== "recusado") redirect(voltar);
  const jar = await cookies();
  jar.set(COOKIE_CONSENTIMENTO, valorConsentimento(e, idsDoAmbiente(), String(dados.get("mostrados") ?? "")), {
    path: "/", maxAge: VALIDADE_CONSENTIMENTO_S, sameSite: "lax", secure: process.env.NODE_ENV === "production", httpOnly: true,
  });
  if (e === "recusado") {
    // Os pixels gravam no domínio principal (ex.: .lapsmate.com). O Next só guarda um
    // Set-Cookie por nome, por isso apaga-se nesse domínio; sem domínio reconhecível
    // (ex.: localhost), no próprio endereço.
    const host = ((await headers()).get("host") ?? "").split(":")[0].replace(/^www\./, "");
    const dominio = /^[a-z0-9.-]+\.[a-z]{2,}$/.test(host) ? host : null;
    for (const nome of cookiesDosPixeis(jar.getAll().map((c) => c.name))) {
      if (dominio) jar.delete({ name: nome, path: "/", domain: `.${dominio}` });
      else jar.delete(nome);
    }
  }
  redirect(voltar);
}
