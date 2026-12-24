"use server";

import { hasLocale, HTML_LANG } from "@/i18n/config";
import { exigirConta } from "@/lib/conta";
import { lerResultado, PARA, type ResultadoSetupIa, SETUP_IA_ABERTO } from "@/lib/setup-ia";
import { supabaseConfigurado } from "@/lib/supabase-cliente";

export type EstadoSetupIa = {
  resultado: ResultadoSetupIa | null;
  erro?: "para" | "plano" | "limite" | "configurar" | "semRegras" | "demorado" | "falhou";
};

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
/** A página tem 60 s (maxDuration); a resposta da IA pode demorar. */
const PRAZO_MS = 55_000;

/** Pede sugestões novas ao engenheiro de setup (função do Supabase, com o JWT do piloto). */
export async function pedirSetupIa(anterior: EstadoSetupIa, dados: FormData): Promise<EstadoSetupIa> {
  const lang = String(dados.get("lang") ?? "");
  const sessao = String(dados.get("sessao") ?? "").toLowerCase();
  const falha = (erro: EstadoSetupIa["erro"]): EstadoSetupIa => ({ ...anterior, erro });
  if (!SETUP_IA_ABERTO) return falha("configurar");
  const para = String(dados.get("para") ?? "");
  if (!hasLocale(lang) || !UUID.test(sessao)) return falha("falhou");
  // Sem saber para que sessão é o setup não se sabe se já há parc fermé: tem de se escolher.
  if (!(PARA as readonly string[]).includes(para)) return falha("para");
  const conta = await exigirConta(lang, `/${lang}/conta/sessoes/${sessao}`);
  const cfg = supabaseConfigurado();
  if (!conta || !cfg) return falha("falhou");
  const { data } = await conta.supabase.auth.getSession();
  const token = data.session?.access_token;
  if (!token) return falha("falhou");

  let r: Response;
  try {
    r = await fetch(`${cfg.url}/functions/v1/setup-engenheiro`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}`, apikey: cfg.chave, "Content-Type": "application/json" },
      body: JSON.stringify({ session_id: sessao, para, lingua: HTML_LANG[lang] }),
      signal: AbortSignal.timeout(PRAZO_MS),
      cache: "no-store",
    });
  } catch (e) {
    // A função do Supabase pode acabar na mesma e guardar a sugestão (aparece ao recarregar).
    return falha(e instanceof Error && e.name === "TimeoutError" ? "demorado" : "falhou");
  }
  let corpo: { ok?: unknown; erro?: unknown; resultado?: unknown } = {};
  try {
    corpo = await r.json();
  } catch {
    corpo = {};
  }
  if (r.status === 402) return falha("plano");
  if (r.status === 429) return falha("limite");
  if (r.status === 422) return falha("semRegras");
  if (r.status === 503 && corpo.erro === "ia por configurar") return falha("configurar");
  // Função por publicar: o 404 é do Supabase, não da nossa função (essa responde ok: false).
  if (r.status === 404 && corpo.ok !== false) return falha("configurar");
  if (!r.ok || corpo.ok !== true) return falha("falhou");
  const resultado = lerResultado(corpo.resultado);
  return resultado ? { resultado } : falha("falhou");
}
