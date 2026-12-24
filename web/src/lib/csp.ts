import { origemMedia } from "./clips.ts";
import { cspPixeis, idsDoAmbiente } from "./consentimento.ts";

/** CSP estrita com um nonce novo em cada pedido: só correm os scripts do próprio Next.js
 *  (com o nonce) e os que eles carregam ('strict-dynamic'); nada de scripts injetados.
 *  Os estilos em atributos (ex.: next/image) precisam de 'unsafe-inline' nos estilos.
 *  CAPTCHA (Cloudflare Turnstile, em /entrar e /registo): o script é inserido pelo nosso código
 *  (aceite por 'strict-dynamic'; o domínio no script-src só serve browsers sem CSP 3) e o
 *  desafio corre num iframe desse domínio (frame-src). */
const TURNSTILE = "https://challenges.cloudflare.com";

/** Conversa por voz no debrief: o único servidor a que o SDK da ElevenLabs se liga com o bilhete.
 *  O som vai por WebRTC (a CSP não o governa); por aqui passam a sinalização (wss) e as perguntas
 *  dele quando a ligação falha ou volta (https). O worklet de áudio é servido por nós ('self').
 *  Lido no código do pacote 1.45.0: ao mudar de versão, ver outra vez. */
const VOZ = ["wss://livekit.rtc.elevenlabs.io", "https://livekit.rtc.elevenlabs.io"];

/** `voz`: só na página da sessão aberta para falar (conversa-pagina.ts). */
export function csp(nonce: string, { voz = false }: { voz?: boolean } = {}): string {
  const dev = process.env.NODE_ENV === "development";
  // Pixels (4.2): as origens só entram se houver ids configurados; os scripts só carregam
  // depois de o visitante aceitar (decidido no layout).
  const px = cspPixeis(idsDoAmbiente());
  const mais = (l: string[]) => (l.length ? ` ${l.join(" ")}` : "");
  const supabaseMedia = origemMedia(process.env.SUPABASE_URL);
  return [
    "default-src 'self'",
    `script-src 'self' 'nonce-${nonce}' 'strict-dynamic' ${TURNSTILE}${mais(px.script)}${dev ? " 'unsafe-eval'" : ""}`,
    "style-src 'self' 'unsafe-inline'",
    `img-src 'self' blob: data:${mais(px.img)}`,
    "font-src 'self'",
    // A voz do debrief toca-se a partir de um blob: (o WAV vem da própria rota do site). Os
    // clips (1.14) tocam-se de links assinados do Storage do Supabase (só essa origem).
    `media-src 'self' blob:${supabaseMedia ? ` ${supabaseMedia}` : ""}`,
    `connect-src 'self'${mais(px.connect)}${mais(voz ? VOZ : [])}`,
    `frame-src ${TURNSTILE}${mais(px.frame)}`,
    "object-src 'none'",
    "base-uri 'none'",
    "form-action 'self'",
    "frame-ancestors 'none'",
    "upgrade-insecure-requests",
  ].join("; ");
}
