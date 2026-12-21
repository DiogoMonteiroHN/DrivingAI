"use server";

import { redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import prontidao from "@/i18n/prontidao.json";
import { exigirSuperAdmin } from "@/lib/admin";
import { exigeProntidao, faltas, type Prontidao } from "@/lib/prontidao-linguas";

// Super Admin → Línguas (passo 6.7): juntar uma língua (começa em preparação) e mudar o estado.
// A base de dados volta a confirmar o Super Admin com 2FA e os formatos. Subir de estado
// (em preparação → beta → ativa) só com a língua pronta; descer, sempre: textos, páginas legais e voz do repositório (i18n/prontidao.json) e a
// voz da conversa (voz_config). ⚠️ A base de dados não vê o repositório: um Super Admin que chame
// definir_estado_lingua diretamente pela API salta esta verificação.

const CODIGO = /^[a-z]{2}-[A-Z]{2}$/;
const CAMINHO = /^[a-z]{2}$/;
const ESTADOS = ["em-preparacao", "beta", "ativa"] as const;

function voltar(lang: string, q: string): never {
  redirect(`/${hasLocale(lang) ? lang : "pt"}/admin/linguas?${q}`);
}

export async function criarLingua(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  const codigo = String(dados.get("codigo") ?? "").trim();
  const caminho = String(dados.get("caminho") ?? "").trim();
  // deno-lint-ignore no-control-regex
  const nome = String(dados.get("nome") ?? "").replace(/[\u0000-\u001f\u007f]/g, "").trim().slice(0, 60);
  if (!CODIGO.test(codigo) || !CAMINHO.test(caminho) || !nome) voltar(lang, "erro=criar");
  const { error } = await supabase.rpc("criar_lingua", { p_codigo: codigo, p_caminho: caminho, p_nome: nome });
  voltar(lang, error ? (error.code === "23505" ? "erro=repetida" : "erro=criar") : "ok=criada");
}

export async function definirEstado(dados: FormData): Promise<void> {
  const lang = String(dados.get("lang") ?? "");
  const supabase = await exigirSuperAdmin();
  const codigo = String(dados.get("codigo") ?? "");
  const estado = String(dados.get("estado") ?? "");
  if (!CODIGO.test(codigo) || !(ESTADOS as readonly string[]).includes(estado)) voltar(lang, "erro=estado");
  // Subir (em preparação → beta → ativa) exige a língua pronta; descer ou ficar, nunca.
  const { data: atual, error: e1 } = await supabase.from("linguas").select("estado").eq("codigo", codigo).maybeSingle();
  if (e1) voltar(lang, "erro=estado");
  if (exigeProntidao(estado, (atual as { estado?: string } | null)?.estado)) {
    const { data: voz, error: e2 } = await supabase.from("voz_config").select("lingua").eq("lingua", codigo).maybeSingle();
    if (e2) voltar(lang, "erro=estado");
    if (faltas(prontidao as Prontidao, codigo, voz !== null).length > 0) voltar(lang, "erro=incompleta");
  }
  const { error } = await supabase.rpc("definir_estado_lingua", { p_codigo: codigo, p_estado: estado });
  voltar(lang, error ? "erro=estado" : "ok=estado");
}
