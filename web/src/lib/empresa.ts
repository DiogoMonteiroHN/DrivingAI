import "server-only";
import { unstable_cache } from "next/cache";
import { createClient } from "@supabase/supabase-js";
import type { DadosEmpresa } from "@/legal/tipos";
import { supabaseConfigurado } from "./supabase-cliente";

type Linha = { nome: string; nif: string; morada: string; email: string; email_privacidade: string; ral: string; telefone: string };

export const ETIQUETA_EMPRESA = "empresa";

/** Lê a linha (sem cookies: são dados públicos). Erro lança, para não ficar em cache. */
async function lerEmpresa(): Promise<DadosEmpresa> {
  const cfg = supabaseConfigurado();
  if (!cfg) return {};
  const sb = createClient(cfg.url, cfg.chave, {
    auth: { persistSession: false, autoRefreshToken: false },
    global: { fetch: (u, i) => fetch(u, { ...i, signal: AbortSignal.timeout(5_000) }) },
  });
  const { data, error } = await sb.from("empresa").select("nome, nif, morada, email, email_privacidade, ral, telefone").maybeSingle();
  if (error) throw new Error("empresa indisponível");
  if (!data) return {};
  const l = data as Linha;
  return { EMPRESA: l.nome, NIF: l.nif, MORADA: l.morada, EMAIL: l.email, EMAIL_PRIVACIDADE: l.email_privacidade, RAL: l.ral, TELEFONE: l.telefone };
}

/** Guardado em cache (os visitantes das páginas legais não fazem pedidos ao Supabase); o
 *  Super Admin renova-a ao gravar (revalidateTag). Se a leitura falhar, as páginas mostram os
 *  marcadores ([NOME DA EMPRESA], …) em vez de partir. */
const emCache = unstable_cache(lerEmpresa, ["empresa-v2"], { tags: [ETIQUETA_EMPRESA], revalidate: 3600 });

export async function dadosEmpresa(): Promise<DadosEmpresa> {
  try {
    return await emCache();
  } catch {
    return {};
  }
}

/** Para o Super Admin: sempre a linha atual (sem cache). */
export async function dadosEmpresaFrescos(): Promise<DadosEmpresa> {
  try {
    return await lerEmpresa();
  } catch {
    return {};
  }
}
