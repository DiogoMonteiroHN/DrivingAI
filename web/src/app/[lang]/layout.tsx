import type { Metadata } from "next";
import { Barlow_Condensed, Barlow_Semi_Condensed, Inter } from "next/font/google";
import { notFound } from "next/navigation";
import { cookies } from "next/headers";
import { connection } from "next/server";
import { COOKIE_TEMA, HTML_LANG, hasLocale, temaValido } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { linguasDisponiveis } from "@/lib/linguas";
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
  const tema = temaValido((await cookies()).get(COOKIE_TEMA)?.value);
  return (
    <html
      lang={HTML_LANG[lang]}
      data-theme={tema}
      className={`${barlowCondensed.variable} ${barlowSemi.variable} ${inter.variable} h-full antialiased`}
    >
      <body className="flex min-h-full flex-col">{children}</body>
    </html>
  );
}
