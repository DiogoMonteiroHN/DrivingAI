import type { Metadata } from "next";
import { Barlow_Condensed, Barlow_Semi_Condensed, Inter } from "next/font/google";
import { notFound } from "next/navigation";
import { connection } from "next/server";
import { HTML_LANG, LOCALES, hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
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
  const d = await getDictionary(lang);
  return {
    title: d.meta.title,
    description: d.meta.description,
    alternates: {
      languages: Object.fromEntries(LOCALES.map((l) => [HTML_LANG[l], `/${l}`])),
    },
  };
}

export default async function LangLayout({ children, params }: LayoutProps<"/[lang]">) {
  // Cada pedido tem o seu nonce (CSP em src/proxy.ts): a página é feita no pedido.
  await connection();
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  return (
    // O site começa claro; o utilizador escolhe (botão), nunca o sistema.
    <html
      lang={HTML_LANG[lang]}
      data-theme="claro"
      className={`${barlowCondensed.variable} ${barlowSemi.variable} ${inter.variable} h-full antialiased`}
    >
      <body className="flex min-h-full flex-col">{children}</body>
    </html>
  );
}
