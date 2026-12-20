import { ImageResponse } from "next/og";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { nivelValido } from "@/lib/licenca";
import { lerCartao } from "./dados";

// Imagem para as redes sociais (1200×630) do cartão da licença. Cores da marca (tema escuro).
export const size = { width: 1200, height: 630 };
export const contentType = "image/png";

export default async function Imagem({ params }: { params: Promise<{ lang: string; nome: string }> }) {
  const { lang, nome } = await params;
  const l = hasLocale(lang) ? lang : "pt";
  const d = await getDictionary(l);
  const c = await lerCartao(decodeURIComponent(nome));
  const nivel = c ? (d.conta.licenca.niveis as Record<string, string>)[nivelValido(c.nivel)] : "";
  return new ImageResponse(
    (
      <div style={{ width: "100%", height: "100%", display: "flex", flexDirection: "column", justifyContent: "space-between",
        background: "#2a2724", color: "#f4efe6", padding: 72, fontSize: 36 }}>
        <div style={{ display: "flex", color: "#e0915a", fontSize: 32, letterSpacing: 2 }}>{d.cartao.feitaCom.toUpperCase()}</div>
        {c ? (
          <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
            <div style={{ display: "flex", fontSize: 56 }}>{c.nome_publico}</div>
            <div style={{ display: "flex", fontSize: 110, fontWeight: 700, color: "#b77cf2" }}>{nivel}</div>
            <div style={{ display: "flex", gap: 48, color: "#d9d1c4" }}>
              <span>{d.conta.licenca.pontos}: {c.pontos}</span>
              {c.seguranca !== null && <span>{d.conta.licenca.seguranca}: {c.seguranca}/100</span>}
              <span>{d.conta.licenca.corridasLimpas}: {c.corridas_limpas}</span>
            </div>
          </div>
        ) : (
          <div style={{ display: "flex" }}>{d.cartao.naoPublica}</div>
        )}
        <div style={{ display: "flex", fontSize: 40, fontWeight: 700 }}>LapsMate</div>
      </div>
    ),
    size,
  );
}
