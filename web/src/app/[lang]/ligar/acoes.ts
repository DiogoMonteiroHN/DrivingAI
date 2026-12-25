"use server";

import { sessaoVerificada } from "@/lib/segundo-passo";
import { supabaseServidor } from "@/lib/supabase";

export type EstadoLigar =
  | { passo: "codigo"; erro?: "invalido" | "limite" | "precisa2fa" | "sessao" | "erro" }
  | { passo: "confirmar"; codigo: string; segundos: number; pais: string | null; versao: string | null }
  | { passo: "feito" };

/** Código como o piloto o escreveu → 8 símbolos (sem traços nem espaços), ou null. */
function limpar(v: FormDataEntryValue | null): string | null {
  const c = String(v ?? "").toUpperCase().replace(/[\s-]/g, "");
  return /^[A-HJ-NP-Z2-9]{8}$/.test(c) ? c : null;
}

function erroDe(e: { message?: string } | null): "precisa2fa" | "erro" {
  return e?.message?.includes("precisa_2fa") ? "precisa2fa" : "erro";
}

/** Passo 1 (ver) e passo 2 (confirmar). A base de dados verifica quem é o piloto, a 2FA e
 *  as tentativas; aqui só se valida o formato e se volta a confirmar a sessão. */
export async function ligar(_antes: EstadoLigar, dados: FormData): Promise<EstadoLigar> {
  const supabase = await supabaseServidor();
  if (!supabase) return { passo: "codigo", erro: "erro" };
  const s = await sessaoVerificada(supabase);
  if (!s) return { passo: "codigo", erro: "sessao" };
  if (s.falta) return { passo: "codigo", erro: "precisa2fa" };
  const acao = String(dados.get("acao") ?? "");
  if (acao === "cancelar") return { passo: "codigo" };
  const codigo = limpar(dados.get("codigo"));
  if (!codigo) return { passo: "codigo", erro: "invalido" };

  if (acao === "ver") {
    const { data, error } = await supabase.rpc("ver_ligacao", { p_codigo: codigo }).single();
    if (error) return { passo: "codigo", erro: erroDe(error) };
    const r = data as { estado: string; pedido_ha_s: number | null; pais: string | null; versao_app: string | null };
    if (r.estado !== "ok") return { passo: "codigo", erro: r.estado === "limite" ? "limite" : "invalido" };
    return { passo: "confirmar", codigo, segundos: r.pedido_ha_s ?? 0, pais: r.pais, versao: r.versao_app };
  }
  if (acao === "confirmar") {
    const { data, error } = await supabase.rpc("confirmar_ligacao", { p_codigo: codigo });
    if (error) return { passo: "codigo", erro: erroDe(error) };
    if (data === "ok") return { passo: "feito" };
    return { passo: "codigo", erro: data === "limite" ? "limite" : "invalido" };
  }
  return { passo: "codigo", erro: "erro" };
}
