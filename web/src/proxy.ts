import { createServerClient } from "@supabase/ssr";
import { type NextRequest, NextResponse } from "next/server";
import { COOKIE_LINGUA, hasLocale, pickLocale } from "./i18n/config";

/** CSP estrita com um nonce novo em cada pedido: só correm os scripts do próprio Next.js
 *  (com o nonce) e os que eles carregam ('strict-dynamic'); nada de scripts injetados.
 *  Os estilos em atributos (ex.: next/image) precisam de 'unsafe-inline' nos estilos. */
function csp(nonce: string): string {
  const dev = process.env.NODE_ENV === "development";
  return [
    "default-src 'self'",
    `script-src 'self' 'nonce-${nonce}' 'strict-dynamic'${dev ? " 'unsafe-eval'" : ""}`,
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' blob: data:",
    "font-src 'self'",
    "connect-src 'self'",
    "object-src 'none'",
    "base-uri 'none'",
    "form-action 'self'",
    "frame-ancestors 'none'",
    "upgrade-insecure-requests",
  ].join("; ");
}

const UM_ANO = 60 * 60 * 24 * 365;

type CookieNovo = { name: string; value: string; options: Record<string, unknown> };

/** Renova a sessão do Supabase (cookies), só se já houver uma: visitantes sem conta não
 *  pagam nenhum pedido ao Supabase. Os cookies novos vão para o pedido (as páginas leem-nos
 *  já) e para a resposta (o browser guarda-os). */
async function renovarSessao(request: NextRequest): Promise<CookieNovo[]> {
  const url = process.env.NEXT_PUBLIC_SUPABASE_URL;
  const chave = process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY;
  if (!url?.startsWith("https://") || !chave) return [];
  if (!request.cookies.getAll().some((c) => c.name.startsWith("sb-"))) return [];
  const novos: CookieNovo[] = [];
  const supabase = createServerClient(url, chave, {
    cookies: {
      getAll: () => request.cookies.getAll(),
      setAll(lista) {
        for (const c of lista) {
          request.cookies.set(c.name, c.value);
          novos.push(c);
        }
      },
    },
  });
  // getUser valida o token no Auth (e renova-o se for preciso).
  await supabase.auth.getUser().catch(() => null);
  return novos;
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
  const novos = await renovarSessao(request);
  const nonce = Buffer.from(crypto.randomUUID()).toString("base64");
  const politica = csp(nonce);
  const headers = new Headers(request.headers);
  headers.set("x-nonce", nonce);
  // A página de "não encontrado" usa isto para falar a língua certa.
  headers.set("x-lingua", first);
  headers.set("Content-Security-Policy", politica);
  const res = NextResponse.next({ request: { headers } });
  res.headers.set("Content-Security-Policy", politica);
  if (request.cookies.get(COOKIE_LINGUA)?.value !== first) {
    res.cookies.set(COOKIE_LINGUA, first, { path: "/", maxAge: UM_ANO, sameSite: "lax" });
  }
  for (const c of novos) res.cookies.set(c.name, c.value, c.options);
  return res;
}

export const config = {
  // Nada interno do Next nem ficheiros estáticos conhecidos; nem pré-carregamentos de links.
  matcher: [
    {
      source: "/((?!_next/|.*\\.(?:png|jpe?g|gif|svg|ico|webp|avif|txt|xml|webmanifest|woff2?)$).*)",
      missing: [
        { type: "header", key: "next-router-prefetch" },
        { type: "header", key: "purpose", value: "prefetch" },
      ],
    },
  ],
};
