import { NextResponse } from "next/server";
import { hasLocale, HTML_LANG } from "@/i18n/config";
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
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return erro(401, "sessao");
  const { data: msg } = await supabase
    .from("debrief_mensagens")
    .select("texto")
    .eq("id", m)
    .eq("session_id", sessao)
    .eq("papel", "engenheiro")
    .maybeSingle();
  if (!msg) return erro(404, "mensagem");
  const { data: s } = await supabase.auth.getSession();
  const token = s.session?.access_token;
  if (!token) return erro(401, "sessao");

  const pedacos: Uint8Array[] = [];
  let total = 0;
  for (const texto of partirTexto(msg.texto as string, MAX_PEDACO)) {
    let r: Response;
    try {
      r = await fetch(`${url}/functions/v1/voz`, {
        method: "POST",
        headers: { Authorization: `Bearer ${token}`, apikey: anon, "Content-Type": "application/json" },
        body: JSON.stringify({ texto, lingua: HTML_LANG[lang] }),
        signal: AbortSignal.timeout(20_000),
        cache: "no-store",
      });
    } catch {
      return erro(503, "falhou");
    }
    if (r.status === 403) return erro(403, "plano");
    if (r.status === 429) return erro(429, "limite");
    if (r.status === 503) return erro(503, "configurar");
    if (!r.ok || r.headers.get("content-type") !== "application/octet-stream") return erro(502, "falhou");
    const som = new Uint8Array(await r.arrayBuffer());
    total += som.byteLength;
    if (som.byteLength === 0 || som.byteLength % 2 !== 0 || total > MAX_SOM) return erro(502, "falhou");
    pedacos.push(som);
  }
  if (pedacos.length === 0) return erro(404, "mensagem");
  const wav = pcmParaWav(pedacos);
  return new NextResponse(new Blob([wav as Uint8Array<ArrayBuffer>]), {
    headers: { "Content-Type": "audio/wav", "Cache-Control": "private, no-store" },
  });
}

// Até 4 pedaços de 20 s cada (2 000 caracteres): dá folga dentro de 90 s.
export const maxDuration = 90;
