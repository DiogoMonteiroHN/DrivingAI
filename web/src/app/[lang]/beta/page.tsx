import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { Cabecalho } from "../cabecalho";

// Página pública da beta fechada (4.7): o que é e como pedir para entrar. A inscrição é feita
// na conta (/conta/beta, com consentimento). Sem números de pilotos nem promessas de datas.
export async function generateMetadata({ params }: PageProps<"/[lang]/beta">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const d = await getDictionary(lang);
  return { title: d.publico.beta.titulo, description: d.publico.beta.intro };
}

export default async function BetaPublica({ params }: PageProps<"/[lang]/beta">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.publico.beta;
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-3xl flex-1 flex-col gap-6 px-5 py-10">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <p className="text-lg text-texto-2">{t.intro}</p>
        <section aria-labelledby="como" className="flex flex-col gap-3">
          <h2 id="como" className="font-titulo text-2xl font-bold">{t.comoTitulo}</h2>
          <ol className="flex list-decimal flex-col gap-2 pl-6">
            {(t.passos as string[]).map((p) => <li key={p}>{p}</li>)}
          </ol>
        </section>
        <section aria-labelledby="recebes" className="flex flex-col gap-3">
          <h2 id="recebes" className="font-titulo text-2xl font-bold">{t.recebesTitulo}</h2>
          <ul className="flex list-disc flex-col gap-2 pl-6">
            {(t.recebes as string[]).map((p) => <li key={p}>{p}</li>)}
          </ul>
        </section>
        <div className="flex flex-wrap gap-3">
          <Link href={`/${lang}/conta/beta`} className="inline-flex min-h-11 items-center rounded-lg bg-botao px-4 text-white">{t.inscrever}</Link>
          <Link href={`/${lang}/registo`} className="inline-flex min-h-11 items-center rounded-lg border border-linha-forte px-4">{t.criarConta}</Link>
        </div>
        <p className="text-sm text-texto-3">{t.nota}</p>
      </main>
    </>
  );
}
