import type { Metadata } from "next";
import { Suspense } from "react";
import { Barlow_Condensed, Barlow_Semi_Condensed, Inter } from "next/font/google";
import { notFound } from "next/navigation";
import { cookies, headers } from "next/headers";
import { connection } from "next/server";
import { COOKIE_TEMA, HTML_LANG, hasLocale, temaValido } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { linguasDisponiveis } from "@/lib/linguas";
import { chavesAtivas, COOKIE_CONSENTIMENTO, fornecedoresAtivos, idsDoAmbiente, lerConsentimento, temPixeis } from "@/lib/consentimento";
import { BannerCookies } from "./banner-cookies";
import { Pixeis } from "./pixeis";
import "../globals.css";

// Tipos de letra servidos pelo próprio site (next/font): nenhum pedido ao Google no browser.
const barlowCondensed = Barlow_Condensed({
  variable: "--font-barlow-condensed",
  subsets: ["latin", "latin-ext"],
  weight: ["500", "700"],
});
const barlowSemi = Barlow_Semi_Condensed({
  variable: "--font-barlow-semi",
  subsets: ["latin", "latin-ext"],
  weight: ["700"],
  style: ["italic"],
});
const inter = Inter({ variable: "--font-inter", subsets: ["latin", "latin-ext"] });

export async function generateMetadata({ params }: LayoutProps<"/[lang]">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const [d, { visiveis }] = await Promise.all([getDictionary(lang), linguasDisponiveis()]);
  return {
    // Endereço público do site (domínio por decidir: PLANO §12).
    metadataBase: new URL(process.env.SITE_URL ?? "https://lapsmate.com"),
    title: d.meta.title,
    description: d.meta.description,
    alternates: {
      canonical: `/${lang}`,
      languages: {
        ...Object.fromEntries(visiveis.map((l) => [HTML_LANG[l], `/${l}`])),
        "x-default": "/",
      },
    },
  };
}

export default async function LangLayout({ children, params }: LayoutProps<"/[lang]">) {
  // Cada pedido tem o seu nonce (CSP em src/proxy.ts): a página é feita no pedido.
  await connection();
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  // O site começa claro; o utilizador escolhe (botão, guardado num cookie), nunca o sistema.
  const jar = await cookies();
  const tema = temaValido(jar.get(COOKIE_TEMA)?.value);
  // Pixels (4.2): só com ids configurados; o banner até haver escolha; os scripts só depois
  // de aceitar.
  const ids = idsDoAmbiente();
  const escolha = temPixeis(ids) ? lerConsentimento(jar.get(COOKIE_CONSENTIMENTO)?.value, ids) : null;
  const nonce = (await headers()).get("x-nonce") ?? "";
  const tc = temPixeis(ids) && escolha === null ? (await getDictionary(lang)).cookies : null;
  return (
    <html
      lang={HTML_LANG[lang]}
      data-theme={tema}
      className={`${barlowCondensed.variable} ${barlowSemi.variable} ${inter.variable} h-full antialiased`}
    >
      <body className="flex min-h-full flex-col">
        {children}
        {tc && <BannerCookies lang={lang} mostrados={chavesAtivas(ids).join(",")} t={{ ...tc, texto: tc.texto.replace("{fornecedores}", () => fornecedoresAtivos(ids).join(", ")) }} />}
        {escolha === "aceito" && (
          // useSearchParams pede um Suspense à volta (os pixels não desenham nada).
          <Suspense fallback={null}>
            <Pixeis lang={lang} meta={ids.meta} google={ids.google} tiktok={ids.tiktok} nonce={nonce} />
          </Suspense>
        )}
      </body>
    </html>
  );
}
