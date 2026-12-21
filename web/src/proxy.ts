import { type NextRequest, NextResponse } from "next/server";
import { COOKIE_LINGUA, hasLocale, pickLocale } from "./i18n/config";
import { type CookieNovo, criarCliente } from "./lib/supabase-cliente";
import { cspPixeis, idsDoAmbiente } from "./lib/consentimento";
import { origemMedia } from "./lib/clips";

/** CSP estrita com um nonce novo em cada pedido: só correm os scripts do próprio Next.js
 *  (com o nonce) e os que eles carregam ('strict-dynamic'); nada de scripts injetados.
 *  Os estilos em atributos (ex.: next/image) precisam de 'unsafe-inline' nos estilos.
 *  CAPTCHA (Cloudflare Turnstile, em /entrar e /registo): o script é inserido pelo nosso código
 *  (aceite por 'strict-dynamic'; o domínio no script-src só serve browsers sem CSP 3) e o
 *  desafio corre num iframe desse domínio (frame-src). */
const TURNSTILE = "https://challenges.cloudflare.com";

function csp(nonce: string): string {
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
    `connect-src 'self'${mais(px.connect)}`,
    `frame-src ${TURNSTILE}${mais(px.frame)}`,
    "object-src 'none'",
    "base-uri 'none'",
    "form-action 'self'",
    "frame-ancestors 'none'",
    "upgrade-insecure-requests",
  ].join("; ");
}

const UM_ANO = 60 * 60 * 24 * 365;

/** Renova a sessão do Supabase (cookies), só se já houver uma: visitantes sem conta não
 *  pagam nenhum pedido ao Supabase. getClaims valida o token localmente (chaves públicas em
 *  cache) e só vai ao Auth quando é preciso renovar. Os cookies novos vão para o pedido (as
 *  páginas leem-nos já) e para a resposta (o browser guarda-os). */
async function renovarSessao(
  request: NextRequest,
): Promise<{ novos: CookieNovo[]; cabecalhos: Record<string, string>; comSessao: boolean }> {
  const r = { novos: [] as CookieNovo[], cabecalhos: {} as Record<string, string>, comSessao: false };
  if (!request.cookies.getAll().some((c) => c.name.startsWith("sb-"))) return r;
  const supabase = criarCliente({
    getAll: () => request.cookies.getAll(),
    setAll(lista, cabecalhos) {
      for (const c of lista) {
        request.cookies.set(c.name, c.value);
        r.novos.push(c);
      }
      Object.assign(r.cabecalhos, cabecalhos);
    },
  });
  const { data } = (await supabase?.auth.getClaims().catch(() => null)) ?? { data: null };
  r.comSessao = !!data?.claims?.sub;
  return r;
}

export async function proxy(request: NextRequest) {
  const { pathname } = request.nextUrl;
  const first = pathname.split("/")[1] ?? "";
  // Sem língua no caminho: a última escolhida (cookie) ou a do browser.
  if (!hasLocale(first)) {
    const guardada = request.cookies.get(COOKIE_LINGUA)?.value;
    const lingua = hasLocale(guardada) ? guardada : pickLocale(request.headers.get("accept-language"));
    const url = request.nextUrl.clone();
    url.pathname = `/${lingua}${pathname === "/" ? "" : pathname}`;
    const r = NextResponse.redirect(url);
    // A resposta depende da língua e do cookie: nenhuma cache a pode dar a outra pessoa.
    r.headers.set("Vary", "Accept-Language, Cookie");
    r.headers.set("Cache-Control", "private, no-store");
    return r;
  }
  const sessao = await renovarSessao(request);
  const nonce = Buffer.from(crypto.randomUUID()).toString("base64");
  const politica = csp(nonce);
  const headers = new Headers(request.headers);
  headers.set("x-nonce", nonce);
  // Há sessão válida? Decidido aqui (as páginas não voltam a perguntar ao Auth). O valor
  // vindo do cliente é sempre apagado: só o proxy o escreve.
  headers.delete("x-lapsmate-sessao");
  if (sessao.comSessao) headers.set("x-lapsmate-sessao", "1");
  // A página de "não encontrado" usa isto para falar a língua certa.
  headers.set("x-lingua", first);
  headers.set("Content-Security-Policy", politica);
  const res = NextResponse.next({ request: { headers } });
  res.headers.set("Content-Security-Policy", politica);
  if (request.cookies.get(COOKIE_LINGUA)?.value !== first) {
    res.cookies.set(COOKIE_LINGUA, first, { path: "/", maxAge: UM_ANO, sameSite: "lax" });
  }
  for (const c of sessao.novos) res.cookies.set(c.name, c.value, c.options);
  for (const [k, v] of Object.entries(sessao.cabecalhos)) res.headers.set(k, v);
  return res;
}

export const config = {
  // Nada interno do Next nem ficheiros estáticos conhecidos; nem pré-carregamentos de links.
  matcher: [
    {
      source: "/((?!_next/|.*\\.(?:png|jpe?g|gif|svg|ico|webp|avif|txt|xml|webmanifest|woff2?)$)(?!vozes/amostras/[a-zA-Z-]+\\.ogg$)(?!dados/pistas-osm\\.json$).*)",
      missing: [
        { type: "header", key: "next-router-prefetch" },
        { type: "header", key: "purpose", value: "prefetch" },
      ],
    },
  ],
};
