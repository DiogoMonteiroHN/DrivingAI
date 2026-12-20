import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { TEXTOS_LEGAIS } from "@/legal";
import { PaginaLegal } from "../_legal/pagina-legal";

export async function generateMetadata({ params }: PageProps<"/[lang]/cookies">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const t = TEXTOS_LEGAIS[lang].cookies;
  return { title: t.titulo, description: t.resumo };
}

export default async function Pagina({ params }: PageProps<"/[lang]/cookies">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  return <PaginaLegal lang={lang} d={await getDictionary(lang)} doc="cookies" />;
}
