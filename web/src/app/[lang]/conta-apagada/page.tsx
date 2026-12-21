import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { Cabecalho } from "../cabecalho";

// Depois de apagar a conta (RGPD): página pública, sem sessão.
export const metadata: Metadata = { robots: { index: false } };

export default async function ContaApagada({ params }: PageProps<"/[lang]/conta-apagada">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.apagada;
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-3xl flex-1 flex-col gap-6 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <p role="status" className="text-lg text-texto-2">{t.texto}</p>
        <Link href={`/${lang}`} className="inline-flex min-h-11 w-fit items-center rounded-lg bg-botao px-6 text-white">{t.inicio}</Link>
      </main>
    </>
  );
}
