import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { seguinteOpcional } from "@/lib/seguinte";
import { PaginaRegisto } from "./pagina";

export const metadata: Metadata = { robots: { index: false, follow: false } };

// `seguinte`: para onde voltar depois de criar a conta (ex.: um convite para a beta).
export default async function Registo({ params, searchParams }: PageProps<"/[lang]/registo">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const q = await searchParams;
  return <PaginaRegisto lang={lang} convite={null} seguinte={seguinteOpcional(lang, typeof q.seguinte === "string" ? q.seguinte : null)} />;
}
