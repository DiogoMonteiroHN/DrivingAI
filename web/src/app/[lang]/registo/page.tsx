import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { PaginaRegisto } from "./pagina";

export const metadata: Metadata = { robots: { index: false, follow: false } };

export default async function Registo({ params }: PageProps<"/[lang]/registo">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  return <PaginaRegisto lang={lang} convite={null} />;
}
