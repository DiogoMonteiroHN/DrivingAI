import { NextResponse } from "next/server";
import { hasLocale, HTML_LANG } from "@/i18n/config";
import { VERSAO_LEGAL } from "@/legal/tipos";
import { sessaoVerificada } from "@/lib/segundo-passo";
import { supabaseServidor } from "@/lib/supabase";
import { MAX_PEDACO, partirTexto, pcmParaWav } from "@/lib/voz-debrief";

// Voz do debrief (3.3): uma resposta do engenheiro dita pela ElevenLabs, através da função
// `voz` do Supabase (a mesma da app: só planos pagos, limites e cache no servidor; a chave
// nunca chega aqui). O texto vem da base de dados (RLS), nunca do browser: só se ouve o que
// o engenheiro disse nesta sessão a este piloto. Devolve WAV (o <audio> toca-o).

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
/** 2 000 caracteres falados ≈ 2,5 min de PCM a 24 kHz ≈ 7 MB; nunca mais do que isto. */
const MAX_SOM = 12 * 1024 * 1024;

const erro = (status: number, motivo: string) => NextResponse.json({ erro: motivo }, { status, headers: { "Cache-Control": "no-store" } });

export async function GET(req: Request, ctx: RouteContext<"/[lang]/conta/sessoes/[id]/debrief/voz">) {
  // Só do próprio site (outra página não gasta os caracteres do piloto).
  const origem = req.headers.get("sec-fetch-site");
  if (origem !== null && origem !== "same-origin") return erro(403, "origem");
  const { lang, id: idPedido } = await ctx.params;
  const sessao = idPedido.toLowerCase();
  const m = Number(new URL(req.url).searchParams.get("m"));
  if (!hasLocale(lang) || !UUID.test(sessao) || !Number.isSafeInteger(m) || m < 1) return erro(400, "pedido");

  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  const supabase = await supabaseServidor();
  if (!url || !anon || !supabase) return erro(503, "configurar");
  const s = await sessaoVerificada(supabase);
  if (!s) return erro(401, "sessao");
  // Como nas páginas da conta (exigirConta), que esta rota não atravessa: o segundo passo de quem o
  // tem e os Termos de agora aceites. Sem conseguir ler o perfil não se gasta voz nenhuma.
  if (s.falta) return erro(403, "2fa");
  const { data: perfil, error: ePerfil } = await supabase.from("profiles").select("termos_versao").eq("id", s.user.id).maybeSingle();
  if (ePerfil) return erro(502, "falhou");
  if (perfil?.termos_versao !== VERSAO_LEGAL) return erro(403, "termos");
  const { data: msg } = await supabase
    .from("debrief_mensagens")
    .select("texto")
    .eq("id", m)
    .eq("session_id", sessao)
    .eq("papel", "engenheiro")
    .maybeSingle();
  if (!msg) return erro(404, "mensagem");

  // Os pedaços pedem-se ao mesmo tempo (cada um conta 1 pedido no limite por minuto da voz).
  const textos = partirTexto(msg.texto as string, MAX_PEDACO);
  type Pedaco = { som: Uint8Array } | { erro: Response };
  const pedir = async (texto: string): Promise<Pedaco> => {
    let r: Response;
    try {
      r = await fetch(`${url}/functions/v1/voz`, {
        method: "POST",
        headers: { Authorization: `Bearer ${s.token}`, apikey: anon, "Content-Type": "application/json" },
        body: JSON.stringify({ texto, lingua: HTML_LANG[lang] }),
        signal: AbortSignal.timeout(30_000),
        cache: "no-store",
      });
    } catch {
      return { erro: erro(503, "falhou") };
    }
    if (r.status === 401) return { erro: erro(401, "sessao") };
    if (r.status === 403) return { erro: erro(403, "plano") };
    if (r.status === 429) return { erro: erro(429, "limite") };
    if (r.status === 503) return { erro: erro(503, "configurar") };
    if (!r.ok || !(r.headers.get("content-type") ?? "").startsWith("application/octet-stream")) return { erro: erro(502, "falhou") };
    const som = new Uint8Array(await r.arrayBuffer());
    if (som.byteLength === 0 || som.byteLength % 2 !== 0 || som.byteLength > MAX_SOM) return { erro: erro(502, "falhou") };
    return { som };
  };
  const resultados = await Promise.all(textos.map(pedir));
  const falhou = resultados.find((x): x is { erro: Response } => "erro" in x);
  if (falhou) return falhou.erro;
  const pedacos = resultados.map((x) => (x as { som: Uint8Array }).som);
  if (pedacos.reduce((n, p) => n + p.byteLength, 0) > MAX_SOM) return erro(502, "falhou");
  if (pedacos.length === 0) return erro(404, "mensagem");
  const wav = pcmParaWav(pedacos);
  return new NextResponse(new Blob([wav as Uint8Array<ArrayBuffer>]), {
    headers: { "Content-Type": "audio/wav", "Cache-Control": "private, no-store" },
  });
}

// Os pedaços (até ≈ 10 numa resposta de 2 000 caracteres) pedem-se ao mesmo tempo, cada um com
// 30 s no máximo: 60 s chegam.
export const maxDuration = 60;
