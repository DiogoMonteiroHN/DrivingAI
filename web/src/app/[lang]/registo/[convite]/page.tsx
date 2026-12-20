import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { codigoConvite } from "@/lib/convites";
import { PaginaRegisto } from "../pagina";

export const metadata: Metadata = { robots: { index: false, follow: false } };

// Registo pelo link de convite de outro piloto (passo 4.3). Um código mal formado leva ao
// registo normal; se não existir, a conta cria-se na mesma, só não fica ligada a ninguém.
export default async function RegistoConvite({ params }: PageProps<"/[lang]/registo/[convite]">) {
  const { lang, convite } = await params;
  if (!hasLocale(lang)) notFound();
  return <PaginaRegisto lang={lang} convite={codigoConvite(convite)} />;
}
