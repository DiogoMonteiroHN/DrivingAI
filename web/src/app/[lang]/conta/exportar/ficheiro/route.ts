import { hasLocale } from "@/i18n/config";
import { voltasDeCategoriaCerta } from "@/lib/carros-dados";
import { erroExportar, ficheirosDoPiloto, nomeFicheiro, origemDoSite, pedidoExportar, VALIDADE_LINKS_S, voltasCsv } from "@/lib/exportar";
import { sessaoDoPedido } from "@/lib/conta";
import { ondeEntrar } from "@/lib/segundo-passo";
import { supabaseConfigurado } from "@/lib/supabase-cliente";

// Exportar os meus dados: POST de um formulário da página, uma parte de cada vez (uma
// resposta da Vercel tem no máximo 4,5 MB). Tudo o que entra vem de `exportar_meus_dados`,
// que verifica a sessão recente, o 2FA e o limite de pedidos e filtra pelo id do próprio.
export const dynamic = "force-dynamic";

// Redirecionamentos relativos: o browser resolve-os no endereço que usou (atrás de um proxy,
// o `request.url` pode ser a porta interna do Next).
const para = (caminho: string) => new Response(null, { status: 303, headers: { Location: caminho } });
const voltar = (lang: string, erro: string) => para(`/${lang}/conta/exportar?erro=${erro}`);

export async function POST(pedido: Request, ctx: RouteContext<"/[lang]/conta/exportar/ficheiro">) {
  const { lang } = await ctx.params;
  if (!hasLocale(lang)) return new Response(null, { status: 404 });
  // Só formulários deste site (além do SameSite dos cookies): outro site não gasta o limite.
  if (!origemDoSite(pedido.headers.get("Origin"), pedido.url, process.env.SITE_URL)) {
    return new Response(null, { status: 403 });
  }
  const dados = await pedido.formData().catch(() => null);
  const p = pedidoExportar(dados?.get("formato"), dados?.get("parte"), dados?.get("pagina"));
  if (!p) return new Response(null, { status: 400 });
  if (!supabaseConfigurado()) return voltar(lang, "falhou");
  const s = await sessaoDoPedido();
  if (!s || s.falta) return para(ondeEntrar(lang, s, `/${lang}/conta/exportar`));
  const { supabase } = s;
  const { data, error } = await supabase.rpc("exportar_meus_dados", { p_parte: p.parte, p_pagina: p.pagina });
  if (error || !data || typeof data !== "object") return voltar(lang, erroExportar(error?.message));
  const tudo = data as Record<string, unknown>;

  let corpo: string;
  let tipo: string;
  if (p.formato === "json") {
    corpo = JSON.stringify(tudo, null, 1);
    tipo = "application/json; charset=utf-8";
  } else if (p.formato === "csv") {
    // A função não diz de que versão da app é cada sessão: vê-se nas próprias voltas.
    const voltas = (Array.isArray(tudo.laps) ? tudo.laps : []) as { id: string }[];
    corpo = voltasCsv(tudo, await voltasDeCategoriaCerta(supabase, voltas.map((l) => l.id)));
    tipo = "text/csv; charset=utf-8";
  } else {
    // Links curtos com a sessão do piloto (o Storage só os dá para ficheiros que ele lê).
    // Se um lote falhar, não se entrega uma lista a meio sem aviso.
    const linhas: string[] = [];
    const ficheiros = ficheirosDoPiloto(tudo, s.user.id);
    for (const bucket of ["laps", "clips"] as const) {
      const caminhos = ficheiros.filter((x) => x.bucket === bucket).map((x) => x.caminho);
      for (let i = 0; i < caminhos.length; i += 500) {
        const { data: links, error: e } = await supabase.storage.from(bucket)
          .createSignedUrls(caminhos.slice(i, i + 500), VALIDADE_LINKS_S, { download: true });
        if (e || !links) return voltar(lang, "falhou");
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
