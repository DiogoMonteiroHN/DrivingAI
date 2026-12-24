import { NextResponse } from "next/server";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { criarLimite, idDeVolta, lerReferencia } from "@/lib/avancado";
import { carregarArranque, carregarPar, lerContexto } from "@/lib/avancado-dados";
import { supabaseServidor } from "@/lib/supabase";

// Modo avançado de uma sessão: os números para os gráficos, a pedido (o modo simples nunca passa
// por aqui). Sem parâmetros: o arranque (escolhas possíveis, consumo e o par que abre). Com
// `a=<volta>` e, se houver comparação, `b=<origem>:<volta>`: só esse par. Tudo com a sessão do
// piloto e a RLS; o que não é dele, não existe ou não se pode comparar responde igual (404).

const CABECALHOS = { "Cache-Control": "private, no-store" };
const erro = (status: number, motivo: string, mais: Record<string, string> = {}) =>
  NextResponse.json({ erro: motivo }, { status, headers: { ...CABECALHOS, ...mais } });

/** Uma pessoa a trocar de volta não chega aqui; um programa a varrer voltas sim. */
const limite = criarLimite(40, 60_000);

export async function GET(req: Request, ctx: RouteContext<"/[lang]/conta/sessoes/[id]/avancado">) {
  const origem = req.headers.get("sec-fetch-site");
  if (origem !== null && origem !== "same-origin") return erro(403, "origem");
  const { lang, id: idPedido } = await ctx.params;
  const id = idDeVolta(idPedido);
  const q = new URL(req.url).searchParams;
  const [a, b] = [idDeVolta(q.get("a")), lerReferencia(q.get("b"))];
  if (!hasLocale(lang) || !id || (q.has("a") && !a) || (q.has("b") && (!b || !a))) return erro(400, "pedido");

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
  if (c === "erro") return erro(502, "falhou");
  if (!c) return erro(404, "naoEncontrada");
  if (!a) return NextResponse.json(await carregarArranque(c), { headers: CABECALHOS });
  const r = await carregarPar(c, a, b);
  return r.erro ? erro(r.erro === "naoEncontrada" ? 404 : 422, r.erro) : NextResponse.json(r, { headers: CABECALHOS });
}
