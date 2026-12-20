import { type NextRequest, NextResponse } from "next/server";
import { hasLocale } from "@/i18n/config";
import { caminhoSeguinte } from "@/lib/seguinte";
import { supabaseServidor } from "@/lib/supabase";

// O link do e-mail traz token_hash e type=email: troca-se aqui por uma sessão (cookies) e
// segue para a página pedida (só deste site e desta língua).
export async function GET(request: NextRequest, { params }: RouteContext<"/[lang]/auth/confirmar">) {
  const { lang } = await params;
  if (!hasLocale(lang)) return new NextResponse(null, { status: 404 });
  const q = request.nextUrl.searchParams;
  // O endereço público do site (nunca o Host do pedido, que o cliente pode mudar).
  const destino = new URL(process.env.NEXT_PUBLIC_SITE_URL ?? request.url);
  destino.search = "";
  const hash = q.get("token_hash") ?? "";
  const supabase = await supabaseServidor();
  if (supabase && q.get("type") === "email" && /^[0-9a-f]{20,128}$/i.test(hash)) {
    const { error } = await supabase.auth.verifyOtp({ token_hash: hash, type: "email" });
    if (!error) {
      destino.pathname = caminhoSeguinte(lang, q.get("seguinte"));
      return NextResponse.redirect(destino);
    }
  }
  destino.pathname = `/${lang}/entrar`;
  destino.searchParams.set("erro", "link");
  return NextResponse.redirect(destino);
}
