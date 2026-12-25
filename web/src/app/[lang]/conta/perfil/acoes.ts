"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";
import { erroMorada, validarPerfil } from "@/lib/perfil";
import { chamarCorrigirMorada } from "@/lib/perfil-pedido";

const linguaDe = (dados: FormData) => {
  const l = String(dados.get("lang") ?? "");
  return hasLocale(l) ? l : "pt";
};

/** Nome, apelido e nome público: gravados com a sessão do piloto (a base de dados só deixa
 *  mudar estas colunas da própria linha e confere tamanhos, formato e unicidade). */
export async function guardarPerfil(dados: FormData): Promise<void> {
  const lang = linguaDe(dados);
  const aqui = `/${lang}/conta/perfil`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=erro`);
  const v = validarPerfil({ nome: dados.get("nome"), apelido: dados.get("apelido"), nome_publico: dados.get("nome_publico") });
  if (!v.ok) redirect(`${aqui}?erro=campo&campo=${v.campo}`);
  const { data, error } = await conta.supabase.from("profiles").update(v.campos).eq("id", conta.user.id).select("id");
  if (error?.code === "23505") redirect(`${aqui}?erro=nome`);
  if (error?.code === "23514" || error?.code?.startsWith("22")) redirect(`${aqui}?erro=campo`);
  if (error || !Array.isArray(data) || data.length !== 1) redirect(`${aqui}?erro=erro`);
  redirect(`${aqui}?ok=perfil`);
}

/** Morada (sem o país): pela função `corrigir-morada`, que a valida como no registo. */
export async function guardarMorada(dados: FormData): Promise<void> {
  const lang = linguaDe(dados);
  const aqui = `/${lang}/conta/perfil`;
  const conta = await exigirConta(lang, aqui);
  if (!conta) redirect(`${aqui}?erro=${erroMorada(503, undefined)}`);
  const morada: Record<string, string> = {};
  for (const k of ["rua", "numero", "complemento", "codigo_postal", "localidade", "regiao"]) {
    morada[k] = String(dados.get(k) ?? "").slice(0, 200);
  }
  const r = await chamarCorrigirMorada(conta.supabase, morada);
  if (r.status === 200 && r.corpo?.ok === true) redirect(`${aqui}?ok=${r.corpo.morada_validada === true ? "morada" : "moradaPorConfirmar"}`);
  redirect(`${aqui}?erro=${erroMorada(r.status, r.corpo?.erro)}`);
}
