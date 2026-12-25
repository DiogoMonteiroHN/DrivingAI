import { NextResponse } from "next/server";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { criarLimite, idDeVolta } from "@/lib/avancado";
import { lerContexto, type Contexto } from "@/lib/avancado-dados";
import { supabaseServidor } from "@/lib/supabase";

// O que as rotas do modo avançado conferem antes de responder: o pedido vem deste site, há sessão
// (com 2FA, se a conta o tiver), não são pedidos a mais, e a sessão de pista é deste piloto. O que não
// é dele e o que não existe respondem igual (404).

export const CABECALHOS = { "Cache-Control": "private, no-store" };
export const erro = (status: number, motivo: string, mais: Record<string, string> = {}) =>
  NextResponse.json({ erro: motivo }, { status, headers: { ...CABECALHOS, ...mais } });

/** Uma pessoa a trocar de volta não chega aqui; um programa a varrer voltas sim. */
const limite = criarLimite(40, 60_000);

/** `parametros`: os do endereço são válidos? */
export async function abrir(req: Request, params: Promise<{ lang: string; id: string }>, parametros: boolean): Promise<Contexto | NextResponse> {
  const origem = req.headers.get("sec-fetch-site");
  if (origem !== null && origem !== "same-origin") return erro(403, "origem");
  const { lang, id: idPedido } = await params;
  const id = idDeVolta(idPedido);
  if (!hasLocale(lang) || !id || !parametros) return erro(400, "pedido");

  const supabase = await supabaseServidor();
  if (!supabase) return erro(503, "configurar");
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return erro(401, "sessao");
  // Quem tem 2FA tem de o ter passado, como nas páginas da conta (exigirConta).
  const { data: nivel } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  if (nivel?.currentLevel === "aal1" && nivel.nextLevel === "aal2") return erro(403, "2fa");
  const espera = limite(u.user.id);
  if (espera > 0) return erro(429, "limite", { "Retry-After": String(Math.ceil(espera / 1000)) });

  const c = await lerContexto(supabase, u.user.id, id, lang, await getDictionary(lang));
  return c === "erro" ? erro(502, "falhou") : c ?? erro(404, "naoEncontrada");
}
