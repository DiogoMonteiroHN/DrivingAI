import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { Cabecalho } from "../cabecalho";

export async function generateMetadata({ params }: PageProps<"/[lang]/primeiros-passos">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const t = (await getDictionary(lang)).primeirosPassos;
  return { title: t.titulo, description: t.resumo };
}

// Da instalação à primeira volta. Os nomes dos botões e dos menus são os que a app mostra
// (docs/localizacao/textos-app.md): se mudarem lá, mudam aqui.
export default async function PrimeirosPassos({ params }: PageProps<"/[lang]/primeiros-passos">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.primeirosPassos;
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-3xl flex-1 flex-col gap-6 px-5 py-10">
        <header className="flex flex-col gap-2">
          <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
          <p className="text-lg text-texto-2">{t.resumo}</p>
        </header>
        <ol className="flex flex-col gap-3">
          {t.passos.map((p, i) => (
            <li key={p.titulo} className="flex gap-4 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao">
              <span aria-hidden className="font-titulo text-3xl font-bold text-texto-3">{i + 1}</span>
              <div className="flex flex-col gap-1">
                <h2 className="font-titulo text-2xl font-bold">{p.titulo}</h2>
                <p>{p.texto}</p>
                {i === 0 && (
                  <Link href={`/${lang}/conta/pcs`} className="inline-flex min-h-11 w-fit items-center underline underline-offset-4">
                    {d.conta.pcs.titulo}
                  </Link>
                )}
              </div>
            </li>
          ))}
        </ol>
        <section aria-labelledby="nao-funciona" className="flex flex-col gap-3">
          <h2 id="nao-funciona" className="font-titulo text-2xl font-bold">{t.problemasTitulo}</h2>
          <dl className="flex flex-col gap-3">
            {t.problemas.map((p) => (
              <div key={p.titulo}>
                <dt className="font-bold">{p.titulo}</dt>
                <dd className="text-texto-2">{p.texto}</dd>
              </div>
            ))}
          </dl>
        </section>
      </main>
    </>
  );
}
