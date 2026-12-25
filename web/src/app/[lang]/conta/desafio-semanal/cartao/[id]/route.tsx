import { ImageResponse } from "next/og";
import { HTML_LANG, hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { linkConviteCurto } from "@/lib/convites";
import { type DesafioSemanal, janela, type LinhaClassificacao } from "@/lib/desafio-semanal";
import { rotuloCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { supabaseServidor } from "@/lib/supabase";
import { tempoVolta } from "@/lib/tempos";

// Cartão do resultado no desafio semanal (passo 4.9, PLANO §4.23): imagem PNG do próprio,
// só de um desafio que já acabou e onde ficou classificado, com o link de convite. Mostra o
// que a classificação já mostra (nome público, lugar, tempo), nunca país, morada ou sessões.
export async function GET(_pedido: Request, ctx: RouteContext<"/[lang]/conta/desafio-semanal/cartao/[id]">) {
  const { lang, id } = await ctx.params;
  const n = Number(id);
  if (!hasLocale(lang) || !/^\d{1,18}$/.test(id) || !Number.isSafeInteger(n) || n <= 0) return new Response(null, { status: 404 });
  const supabase = await supabaseServidor();
  if (!supabase) return new Response(null, { status: 503 });
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return new Response(null, { status: 401 });
  const { data: mfa } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  if (mfa?.currentLevel === "aal1" && mfa.nextLevel === "aal2") return new Response(null, { status: 401 });
  const [{ data: des }, { data: cl }, { data: codigo }] = await Promise.all([
    supabase.from("desafios_semanais").select("id, semana, jogo, pista, carro, condicao, tempo_minimo_ms").eq("id", n).maybeSingle(),
    supabase.rpc("classificacao_desafio_semanal", { p_desafio: n }),
    supabase.rpc("meu_convite"),
  ]);
  const desafio = des as DesafioSemanal | null;
  const eu = ((cl ?? []) as LinhaClassificacao[]).find((l) => l.eu);
  if (!desafio || !eu || typeof codigo !== "string") return new Response(null, { status: 404 });
  // Só depois de acabar (o resultado já não muda, a não ser que alguém apague voltas ou a conta).
  if (janela(desafio.semana).fim.getTime() > Date.now()) return new Response(null, { status: 404 });
  const d = await getDictionary(lang);
  const t = d.conta.desafioSemanal;
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const imagem = new ImageResponse(
    (
      <div style={{ width: "100%", height: "100%", display: "flex", flexDirection: "column", justifyContent: "space-between",
        background: "#2a2724", color: "#f4efe6", padding: 80, fontSize: 40 }}>
        <div style={{ display: "flex", color: "#e0915a", fontSize: 36, letterSpacing: 3 }}>{t.titulo.toUpperCase()}</div>
        <div style={{ display: "flex", flexDirection: "column", gap: 28 }}>
          <div style={{ display: "flex", fontSize: 56 }}>{rotuloPista(desafio.pista, d.conta.sessoes.pistaId, lang)}</div>
          <div style={{ display: "flex", fontSize: 40, color: "#d9d1c4" }}>
            {`${rotuloCarro(desafio.carro, lang, desafio.jogo)} · ${condicoes[desafio.condicao] ?? desafio.condicao} · ${new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: "UTC" }).format(janela(desafio.semana).inicio)}`}
          </div>
          <div style={{ display: "flex", fontSize: 120, fontWeight: 700, color: "#b77cf2" }}>
            {t.cartaoLugar.replace("{pos}", String(eu.posicao)).replace("{total}", String(eu.total))}
          </div>
          <div style={{ display: "flex", fontSize: 72, fontWeight: 700 }}>{tempoVolta(eu.melhor_ms, SEP_DECIMAL[lang])}</div>
          <div style={{ display: "flex", fontSize: 48 }}>{eu.nome_publico}</div>
        </div>
        <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          <div style={{ display: "flex", fontSize: 44, fontWeight: 700 }}>{d.conta.convites.cartaoConvite}</div>
          <div style={{ display: "flex", fontSize: 34, color: "#e0915a" }}>{linkConviteCurto(process.env.SITE_URL, lang, codigo)}</div>
        </div>
      </div>
    ),
    { width: 1080, height: 1350 },
  );
  const cab = new Headers(imagem.headers);
  cab.set("Cache-Control", "private, no-store");
  cab.set("Content-Disposition", `inline; filename="lapsmate-desafio-${desafio.semana}.png"`);
  return new Response(imagem.body, { status: 200, headers: cab });
}
