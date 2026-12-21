import { ImageResponse } from "next/og";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { codigoConvite, linkConvite, linkConviteCurto } from "@/lib/convites";
import { meusFeitos } from "@/lib/feitos";
import { lerFeito, letraDetalhe, textoCartao } from "@/lib/feitos-id";
import { nivelValido } from "@/lib/licenca";
import { rotuloPista } from "@/lib/pistas";
import { qrSvgDataUri } from "@/lib/qr";
import { supabaseServidor } from "@/lib/supabase";

// Cartão de um feito (passo 4.3): subiu de licença, completou um programa de treino ou ficou
// em 1.º numa ronda. Só do próprio e só quando ele o pede (privado, sem cache); o servidor
// volta a calcular os feitos dele e recusa um que não seja seu. Leva o link de convite e o
// respetivo QR. Nunca tempos de volta, sessões ou morada.
const FORMATOS = {
  "4x5": { width: 1080, height: 1350 },
  "9x16": { width: 1080, height: 1920 },
} as const;

export async function GET(pedido: Request, ctx: RouteContext<"/[lang]/conta/convites/feito/[formato]">) {
  const { lang, formato } = await ctx.params;
  if (!hasLocale(lang) || !Object.hasOwn(FORMATOS, formato)) return new Response(null, { status: 404 });
  const q = new URL(pedido.url).searchParams;
  const pedidoFeito = lerFeito(q.get("tipo"), q.get("id"));
  if (!pedidoFeito) return new Response(null, { status: 404 });
  const supabase = await supabaseServidor();
  if (!supabase) return new Response(null, { status: 503 });
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return new Response(null, { status: 401 });
  const { data: mfa } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  if (mfa?.currentLevel === "aal1" && mfa.nextLevel === "aal2") return new Response(null, { status: 401 });
  const [{ data: perfil }, { data: c }, feitos] = await Promise.all([
    supabase.from("profiles").select("nome_publico").eq("id", u.user.id).maybeSingle(),
    supabase.rpc("meu_convite"),
    meusFeitos(supabase, u.user.id),
  ]);
  const nome = (perfil?.nome_publico as string | undefined) ?? null;
  const codigo = codigoConvite(c);
  const f = feitos?.find((x) => x.tipo === pedidoFeito.tipo && x.id === pedidoFeito.id) ?? null;
  if (!nome || !codigo || !f) return new Response(null, { status: 404 });
  const d = await getDictionary(lang);
  const t = d.conta.convites.feitos;
  const pista = (p: string, jogo: string) => rotuloPista(p, d.conta.sessoes.pistaId, lang, jogo);
  const [titulo, detalheBruto] =
    f.tipo === "licenca" ? [t.cartaoLicenca, (d.conta.licenca.niveis as Record<string, string>)[nivelValido(f.nivel)]]
    : f.tipo === "programa" ? [t.cartaoPrograma, `${(d.conta.treino.programas as Record<string, { nome: string }>)[f.id]?.nome ?? f.id} · ${pista(f.pista, f.jogo)}`]
    : [t.cartaoRonda.replace("{numero}", String(f.numero)), `${f.campeonato} · ${pista(f.pista, f.jogo)}`];
  // Nomes de campeonatos e pistas são texto livre: só caracteres da fonte, e cortados.
  const detalhe = textoCartao(detalheBruto, 90);
  const alto = formato === "9x16";
  const qr = qrSvgDataUri(linkConvite(process.env.SITE_URL, lang, codigo), "#2a2724", "#f4efe6");
  const imagem = new ImageResponse(
    (
      <div style={{ width: "100%", height: "100%", display: "flex", flexDirection: "column", justifyContent: "space-between",
        background: "#2a2724", color: "#f4efe6", padding: alto ? "220px 96px" : 80, fontSize: 40 }}>
        <div style={{ display: "flex", color: "#e0915a", fontSize: 36, letterSpacing: 3 }}>{d.cartao.feitaCom.toUpperCase()}</div>
        <div style={{ display: "flex", flexDirection: "column", gap: alto ? 40 : 28 }}>
          <div style={{ display: "flex", fontSize: 64 }}>{nome}</div>
          <div style={{ display: "flex", fontSize: 56, color: "#d9d1c4" }}>{titulo}</div>
          <div style={{ display: "flex", fontSize: letraDetalhe(detalhe), fontWeight: 700, color: "#b77cf2", lineHeight: 1.1 }}>{detalhe}</div>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 40 }}>
          {/* eslint-disable-next-line @next/next/no-img-element -- imagem dentro do cartão gerado */}
          <img src={qr} width={220} height={220} alt="" />
          <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <div style={{ display: "flex", fontSize: 44, fontWeight: 700 }}>{d.conta.convites.cartaoConvite}</div>
            <div style={{ display: "flex", fontSize: 30, color: "#e0915a" }}>{linkConviteCurto(process.env.SITE_URL, lang, codigo)}</div>
          </div>
        </div>
      </div>
    ),
    size(formato),
  );
  const cab = new Headers(imagem.headers);
  cab.set("Cache-Control", "private, no-store");
  cab.set("Content-Disposition", `inline; filename="lapsmate-feito-${formato}.png"`);
  return new Response(imagem.body, { status: 200, headers: cab });
}

function size(formato: string) {
  return FORMATOS[formato as keyof typeof FORMATOS];
}
