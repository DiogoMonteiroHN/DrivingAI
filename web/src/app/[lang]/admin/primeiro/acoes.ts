"use server";

import { verificarCodigo2fa } from "@/lib/dois-passos";
import { supabaseServidor } from "@/lib/supabase";

export type Estado = { erro?: string; qr?: string; segredo?: string; fator?: string; feito?: boolean };

/** Passo 2: ativar o 2FA (app de autenticação). Devolve o QR para ler na app. */
export async function ativar2fa(): Promise<Estado> {
  const supabase = await supabaseServidor();
  if (!supabase) return { erro: "Serviço por configurar." };
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return { erro: "Entra primeiro." };
  // Fatores por confirmar de tentativas anteriores: saem (senão o novo pode ser recusado).
  const { data: f } = await supabase.auth.mfa.listFactors();
  for (const v of f?.all ?? []) {
    if (v.factor_type === "totp" && v.status !== "verified") await supabase.auth.mfa.unenroll({ factorId: v.id });
  }
  const { data, error } = await supabase.auth.mfa.enroll({ factorType: "totp", friendlyName: "LapsMate" });
  if (error || !data) return { erro: "Não foi possível ativar o 2FA. Tenta outra vez." };
  return { qr: data.totp.qr_code, segredo: data.totp.secret, fator: data.id };
}

/** Passo 2 (fim): confirmar com o código de 6 algarismos da app. */
export async function confirmar2fa(antes: Estado, dados: FormData): Promise<Estado> {
  const supabase = await supabaseServidor();
  if (!supabase) return { erro: "Serviço por configurar." };
  const fator = String(dados.get("fator") ?? "");
  const codigo = String(dados.get("codigo") ?? "").replace(/\s/g, "");
  if (!/^[0-9a-f-]{36}$/.test(fator) || !/^\d{6}$/.test(codigo)) return { ...antes, erro: "Escreve os 6 algarismos da app." };
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return { erro: "Entra primeiro." };
  const r = await verificarCodigo2fa(supabase, u.user.id, fator, codigo);
  if (r === "limite") return { ...antes, erro: "Demasiadas tentativas. Tenta daqui a uma hora." };
  if (r === "sessao") return { erro: "A sessão terminou. Entra outra vez." };
  if (r !== "ok") return { ...antes, erro: "Código errado ou expirado. Tenta com o código novo da app." };
  return { feito: true };
}

/** Passo 3: o código de arranque. Quem decide é a função primeiro-admin do servidor. */
export async function criarAdmin(_antes: Estado, dados: FormData): Promise<Estado> {
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  const supabase = await supabaseServidor();
  if (!url || !anon || !supabase) return { erro: "Serviço por configurar." };
  const { data } = await supabase.auth.getSession();
  const token = data.session?.access_token;
  if (!token) return { erro: "Entra primeiro." };
  const codigo = String(dados.get("codigo") ?? "").slice(0, 200);
  try {
    const r = await fetch(`${url}/functions/v1/primeiro-admin`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify({ codigo }),
      signal: AbortSignal.timeout(15_000),
      cache: "no-store",
    });
    const j = (await r.json().catch(() => null)) as { ok?: boolean; erro?: string } | null;
    if (r.ok && j?.ok) return { feito: true };
    if (r.status === 404) return { erro: "A criação do primeiro Super Admin não está aberta (falta o código de arranque no servidor)." };
    return { erro: typeof j?.erro === "string" ? `Não foi possível: ${j.erro}.` : "Não foi possível. Tenta mais tarde." };
  } catch {
    return { erro: "O servidor não respondeu. Tenta mais tarde." };
  }
}
