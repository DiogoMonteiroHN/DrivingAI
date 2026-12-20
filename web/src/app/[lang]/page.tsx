import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { Cabecalho } from "./cabecalho";

export default async function Inicio({ params }: PageProps<"/[lang]">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);

  return (
    <>
      <Cabecalho lang={lang} d={d} />

      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-14 px-5 py-14">
        <section className="flex flex-col gap-5">
          <p className="text-xs uppercase tracking-[0.2em] text-texto-3">{d.hero.kicker}</p>
          <h1 className="font-titulo text-4xl font-bold leading-tight sm:text-6xl">{d.hero.title}</h1>
          <p className="max-w-2xl text-lg text-texto-2">{d.hero.subtitle}</p>
          <span className="inline-flex min-h-11 w-fit items-center bg-botao px-6 font-titulo text-lg font-bold uppercase tracking-wider text-white">
            {d.hero.cta}
          </span>
        </section>

        <section className="grid gap-px border border-linha bg-linha sm:grid-cols-3">
          {d.features.map((f) => (
            <article key={f.title} className="flex flex-col gap-2 bg-superficie p-5">
              <h2 className="font-titulo text-xl font-bold">{f.title}</h2>
              <p className="text-texto-2">{f.text}</p>
            </article>
          ))}
        </section>
      </main>

      <footer className="border-t border-linha px-5 py-6 text-sm text-texto-3">
        <p>{d.footer.compat}</p>
        <p className="mt-2">{d.footer.disclaimer}</p>
      </footer>
    </>
  );
}
