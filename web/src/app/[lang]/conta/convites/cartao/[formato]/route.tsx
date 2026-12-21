import { ImageResponse } from "next/og";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { codigoConvite, linkConvite, linkConviteCurto } from "@/lib/convites";
import { type Licenca, nivelValido } from "@/lib/licenca";
import { qrSvgDataUri } from "@/lib/qr";
import { supabaseServidor } from "@/lib/supabase";

// Cartão da licença para partilhar nas redes (passo 4.3, PLANO §6C.4): imagem PNG do próprio,
// com o link de convite e o QR (gerado no servidor). Só com sessão; mostra o que a licença pública mostra (nome público,
// nível, pontos e indicadores), nunca tempos, sessões ou morada. No 9:16 há margem grande em
// cima e em baixo, onde as stories põem os botões.
const FORMATOS = {
  "4x5": { width: 1080, height: 1350 },
  "9x16": { width: 1080, height: 1920 },
} as const;

export async function GET(_pedido: Request, ctx: RouteContext<"/[lang]/conta/convites/cartao/[formato]">) {
  const { lang, formato } = await ctx.params;
  if (!hasLocale(lang) || !Object.hasOwn(FORMATOS, formato)) return new Response(null, { status: 404 });
  const size = FORMATOS[formato as keyof typeof FORMATOS];
  const supabase = await supabaseServidor();
  if (!supabase) return new Response(null, { status: 503 });
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) return new Response(null, { status: 401 });
  const { data: mfa } = await supabase.auth.mfa.getAuthenticatorAssuranceLevel();
  if (mfa?.currentLevel === "aal1" && mfa.nextLevel === "aal2") return new Response(null, { status: 401 });
  const [{ data: perfil }, { data: lic }, { data: c }] = await Promise.all([
    supabase.from("profiles").select("nome_publico").eq("id", u.user.id).maybeSingle(),
    supabase.from("licenses").select("nivel, pontos, seguranca, ritmo, consistencia, corridas_limpas")
      .eq("user_id", u.user.id).maybeSingle(),
    supabase.rpc("meu_convite"),
  ]);
  const nome = (perfil?.nome_publico as string | undefined) ?? null;
  const l = lic as Licenca | null;
  const codigo = codigoConvite(c);
  if (!nome || !l || !codigo) return new Response(null, { status: 404 });
  const d = await getDictionary(lang);
  const t = d.conta.licenca;
  const nivel = (t.niveis as Record<string, string>)[nivelValido(l.nivel)];
  const ind = (v: number | null) => (v === null ? "—" : `${v}`);
  const alto = formato === "9x16";
  const qr = qrSvgDataUri(linkConvite(process.env.SITE_URL, lang, codigo), "#2a2724", "#f4efe6");
  const linhas: [string, string][] = [
    [t.pontos, String(l.pontos)],
    [t.seguranca, ind(l.seguranca)],
    [t.ritmo, ind(l.ritmo)],
    [t.consistencia, ind(l.consistencia)],
    [t.corridasLimpas, String(l.corridas_limpas)],
  ];
  const imagem = new ImageResponse(
    (
      <div style={{ width: "100%", height: "100%", display: "flex", flexDirection: "column", justifyContent: "space-between",
        background: "#2a2724", color: "#f4efe6", padding: alto ? "220px 96px" : 80, fontSize: 40 }}>
        <div style={{ display: "flex", color: "#e0915a", fontSize: 36, letterSpacing: 3 }}>{d.cartao.feitaCom.toUpperCase()}</div>
        <div style={{ display: "flex", flexDirection: "column", gap: alto ? 40 : 28 }}>
          <div style={{ display: "flex", fontSize: 64 }}>{nome}</div>
          <div style={{ display: "flex", fontSize: 120, fontWeight: 700, color: "#b77cf2" }}>{nivel}</div>
          <div style={{ display: "flex", flexDirection: "column", gap: 16, color: "#d9d1c4" }}>
            {linhas.map(([k, v]) => (
              <div key={k} style={{ display: "flex", justifyContent: "space-between", borderBottom: "2px solid #4a4540", paddingBottom: 12 }}>
                <span>{k}</span>
                <span style={{ color: "#f4efe6", fontWeight: 700 }}>{v}</span>
              </div>
            ))}
          </div>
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
    size,
  );
  const cab = new Headers(imagem.headers);
  cab.set("Cache-Control", "private, no-store");
  cab.set("Content-Disposition", `inline; filename="lapsmate-${formato}.png"`);
  return new Response(imagem.body, { status: 200, headers: cab });
}
