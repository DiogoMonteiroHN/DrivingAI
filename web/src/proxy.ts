import { type NextRequest, NextResponse } from "next/server";
import { COOKIE_LINGUA, hasLocale, pickLocale } from "./i18n/config";
import { type CookieNovo, criarCliente } from "./lib/supabase-cliente";
import { paginaDaConversa } from "./lib/conversa-pagina";
import { csp } from "./lib/csp";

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
  // Os servidores de voz só entram na página da sessão aberta para falar com o engenheiro.
  const politica = csp(nonce, { voz: paginaDaConversa(request.nextUrl) });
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
      source: "/((?!_next/|.*\\.(?:png|jpe?g|gif|svg|ico|webp|avif|txt|xml|webmanifest|woff2?)$)(?!vozes/amostras/[a-zA-Z-]+\\.ogg$)(?!dados/pistas-osm\\.json$)(?!vendor/elevenlabs/[a-zA-Z]+\\.js$).*)",
      missing: [
        { type: "header", key: "next-router-prefetch" },
        { type: "header", key: "purpose", value: "prefetch" },
      ],
    },
  ],
};
