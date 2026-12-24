// O aviso da ElevenLabs quando uma conversa por voz acaba (docs/CHAMADA.md, 2.3): acerta os segundos
// e o custo. A prova é a assinatura HMAC, feita com o segredo que só está no Vault e na ElevenLabs.
// Pode chegar antes, depois ou nunca, e mais do que uma vez: quem trata disso é liquidar_conversa.
// O que não servir fica para a ronda, que lê a conversa à ElevenLabs.

import { assinaturaValida, lerAte, lerConversa } from "../_shared/chamada-elevenlabs.ts";
import { type LeituraConversa, LIMITES } from "../_shared/chamada-tipos.ts";

export interface Deps {
  /** O segredo do webhook (null = por configurar). Lança se a base de dados falhar. */
  segredo(): Promise<string | null>;
  /** liquidar_conversa. Lança se a base de dados falhar. */
  liquidar(c: LeituraConversa): Promise<void>;
  /** Agora, em segundos (unix). */
  agoraS(): number;
}

const responder = (status: number) =>
  new Response(JSON.stringify({ ok: status === 200 }), { status, headers: { "Content-Type": "application/json" } });

export async function handle(req: Request, d: Deps): Promise<Response> {
  if (req.method !== "POST") return responder(405);
  const assinatura = req.headers.get("ElevenLabs-Signature");
  if (!assinatura) return responder(401);
  const corpo = await lerAte(req, LIMITES.corpoFim).catch(() => null);
  if (corpo === null) return responder(413);
  try {
    const segredo = await d.segredo();
    if (!segredo || !(await assinaturaValida(corpo, assinatura, segredo, d.agoraS()))) return responder(401);
    const c = lerAviso(corpo);
    if (c && (c.estado === "done" || c.estado === "failed")) await d.liquidar(c);
    return responder(200);
  } catch (e) {
    // Só aqui se responde 5xx: a ElevenLabs repete o aviso mais tarde.
    console.error("chamada-fim: base de dados", e instanceof Error && /^[\w ]{1,40}$/.test(e.message) ? e.message : "erro");
    return responder(500);
  }
}

/** A conversa do aviso (null = outro aviso, ou sem os campos esperados). */
function lerAviso(corpo: string): LeituraConversa | null {
  let a: { type?: unknown; data?: unknown } | null = null;
  try {
    a = JSON.parse(corpo);
  } catch { /* assinado, mas não é JSON */ }
  if (a?.type !== "post_call_transcription") return null;
  const c = lerConversa(a.data);
  if (!c) console.error("chamada-fim: aviso com outra forma; fica para a ronda");
  return c;
}
