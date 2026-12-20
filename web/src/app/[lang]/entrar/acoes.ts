"use server";

import { hasLocale } from "@/i18n/config";
import { enviarLink, type EstadoLink } from "@/lib/link-entrada";

export type EstadoEntrar = EstadoLink;

/** Pede um link para entrar. Só contas já registadas (criar conta é em /registo). */
export async function pedirLink(_antes: EstadoEntrar, dados: FormData): Promise<EstadoEntrar> {
  const lang = String(dados.get("lang") ?? "");
  if (!hasLocale(lang)) return { estado: "erro" };
  return enviarLink(lang, String(dados.get("email") ?? ""), String(dados.get("seguinte") ?? ""), false,
    dados.get("cf-turnstile-response"));
}
