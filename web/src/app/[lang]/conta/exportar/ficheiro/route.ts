import { hasLocale } from "@/i18n/config";
import { erroExportar, ficheirosDoPiloto, nomeFicheiro, pedidoExportar, VALIDADE_LINKS_S, voltasCsv } from "@/lib/exportar";
import { supabaseServidor } from "@/lib/supabase";

// Exportar os meus dados: POST de um formulário da página, uma parte de cada vez (uma
// resposta da Vercel tem no máximo 4,5 MB). Tudo o que entra vem de `exportar_meus_dados`,
// que verifica a sessão recente, o 2FA e o limite de pedidos e filtra pelo id do próprio.
export const dynamic = "force-dynamic";

const voltar = (pedido: Request, lang: string, erro: string) =>
  Response.redirect(new URL(`/${lang}/conta/exportar?erro=${erro}`, pedido.url), 303);

export async function POST(pedido: Request, ctx: RouteContext<"/[lang]/conta/exportar/ficheiro">) {
  const { lang } = await ctx.params;
  if (!hasLocale(lang)) return new Response(null, { status: 404 });
  // Só formulários deste site (além do SameSite dos cookies): outro site não gasta o limite.
  const origem = pedido.headers.get("Origin");
  if (origem && origem !== new URL(pedido.url).origin) return new Response(null, { status: 403 });
  const dados = await pedido.formData().catch(() => null);
  const p = pedidoExportar(dados?.get("formato"), dados?.get("parte"), dados?.get("pagina"));
  if (!p) return new Response(null, { status: 400 });
  const supabase = await supabaseServidor();
  if (!supabase) return voltar(pedido, lang, "falhou");
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return Response.redirect(new URL(`/${lang}/entrar?seguinte=/${lang}/conta/exportar`, pedido.url), 303);
  const { data, error } = await supabase.rpc("exportar_meus_dados", { p_parte: p.parte, p_pagina: p.pagina });
  if (error || !data || typeof data !== "object") return voltar(pedido, lang, erroExportar(error?.message));
  const tudo = data as Record<string, unknown>;

  let corpo: string;
  let tipo: string;
  if (p.formato === "json") {
    corpo = JSON.stringify(tudo, null, 1);
    tipo = "application/json; charset=utf-8";
  } else if (p.formato === "csv") {
    corpo = voltasCsv(tudo);
    tipo = "text/csv; charset=utf-8";
  } else {
    // Links curtos com a sessão do piloto (o Storage só os dá para ficheiros que ele lê).
    // Se um lote falhar, não se entrega uma lista a meio sem aviso.
    const linhas: string[] = [];
    const ficheiros = ficheirosDoPiloto(tudo, u.user.id);
    for (const bucket of ["laps", "clips"] as const) {
      const caminhos = ficheiros.filter((x) => x.bucket === bucket).map((x) => x.caminho);
      for (let i = 0; i < caminhos.length; i += 500) {
        const { data: links, error: e } = await supabase.storage.from(bucket)
          .createSignedUrls(caminhos.slice(i, i + 500), VALIDADE_LINKS_S, { download: true });
        if (e || !links) return voltar(pedido, lang, "falhou");
        for (const l of links) if (l.signedUrl) linhas.push(l.signedUrl);
      }
    }
    corpo = linhas.join("\n") + (linhas.length ? "\n" : "");
    tipo = "text/plain; charset=utf-8";
  }
  return new Response(corpo, {
    headers: {
      "Content-Type": tipo,
      "Content-Disposition": `attachment; filename="${nomeFicheiro(p.formato, p.parte, p.pagina, new Date())}"`,
      "Cache-Control": "no-store",
      "X-Content-Type-Options": "nosniff",
    },
  });
}
