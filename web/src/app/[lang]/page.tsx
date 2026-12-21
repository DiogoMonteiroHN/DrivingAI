import Link from "next/link";
import { notFound } from "next/navigation";
import { Gauge, Monitor, Radio } from "lucide-react";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { Cabecalho } from "./cabecalho";
import { LigacoesLegais } from "./_legal/pagina-legal";

// Ícone de cada ponto, pela ordem de `features` nos dicionários (voz, análise, ao lado do jogo).
const ICONES = [Radio, Gauge, Monitor];

// Repositório público do projeto.
const GITHUB = "https://github.com/DiogoMonteiroHN/DrivingAI";

export default async function Inicio({ params }: PageProps<"/[lang]">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);

  return (
    <>
      <Cabecalho lang={lang} d={d} />

      <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-16 px-5 py-12 sm:py-20">
        <section className="grid items-center gap-10 lg:grid-cols-[1.15fr_1fr]">
          <div className="flex flex-col gap-6">
            <p className="font-marca text-lg font-bold text-texto-2 italic">{d.hero.assinatura}</p>
            <h1 className="font-titulo text-4xl leading-[1.05] font-bold text-balance sm:text-6xl">{d.hero.title}</h1>
            <p className="max-w-xl text-lg leading-relaxed text-texto-2">{d.hero.subtitle}</p>
            {/* Ainda não há nada para comprar ou descarregar: é um estado, não um botão. */}
            <p className="inline-flex w-fit items-center gap-2 border border-linha-forte px-4 py-2 text-sm font-semibold text-texto-2">
              <span aria-hidden className="size-2 bg-cobre" />
              {d.hero.cta}
            </p>
          </div>

          {/* Uma mensagem de rádio como as do engenheiro (frase real do catálogo de voz),
              no estilo do ecrã ao vivo: grafite quente (superfície), cantos retos, faixa de corretor. */}
          <figure className="flex flex-col border border-[#47423b] bg-[#322f2b] text-[#f4efe6]">
            <div aria-hidden className="h-2 bg-[repeating-linear-gradient(135deg,#cd1e26_0_12px,#ffffff_12px_24px)]" />
            <div className="flex flex-col gap-5 p-6 sm:p-8">
              <p className="flex items-center gap-2 text-xs font-semibold tracking-[0.12em] text-[#afa698] uppercase">
                <Radio aria-hidden size={16} strokeWidth={1.75} />
                {d.hero.radio.etiqueta}
              </p>
              <blockquote className="font-titulo text-3xl leading-tight font-semibold sm:text-4xl">
                {d.hero.radio.abre}{d.hero.radio.frase}{d.hero.radio.fecha}
              </blockquote>
              <figcaption className="border-t border-[#47423b] pt-4 text-sm text-[#d9d1c4]">{d.hero.radio.nota}</figcaption>
            </div>
          </figure>
        </section>

        <section className="border-t border-linha">
          <ul className="flex flex-col">
            {d.features.map((f, i) => {
              const Icone = ICONES[i] ?? Radio;
              return (
                <li key={f.title} className="grid gap-3 border-b border-linha py-6 sm:grid-cols-[minmax(0,2fr)_minmax(0,3fr)] sm:gap-10">
                  <h2 className="flex items-start gap-3 font-titulo text-2xl font-bold">
                    <Icone aria-hidden size={22} strokeWidth={1.75} className="mt-1 shrink-0 text-cobre" />
                    {f.title}
                  </h2>
                  <p className="max-w-prose text-lg leading-relaxed text-texto-2">{f.text}</p>
                </li>
              );
            })}
          </ul>
        </section>
      </main>

      <footer className="border-t border-linha py-6 text-sm text-texto-3">
        <div className="mx-auto max-w-6xl px-5">
          <p>{d.footer.compat}</p>
          <p className="mt-2">{d.footer.disclaimer}</p>
          <LigacoesLegais lang={lang} />
          <p className="mt-2 flex flex-wrap gap-x-4">
            <Link className="inline-flex min-h-11 items-center underline underline-offset-4 hover:text-texto-2" href={`/${lang}/classificacoes`}>{d.footer.classificacoes}</Link>
            <Link className="inline-flex min-h-11 items-center underline underline-offset-4 hover:text-texto-2" href={`/${lang}/biblioteca`}>{d.footer.biblioteca}</Link>
            <Link className="inline-flex min-h-11 items-center underline underline-offset-4 hover:text-texto-2" href={`/${lang}/beta`}>{d.footer.beta}</Link>
            <Link className="inline-flex min-h-11 items-center underline underline-offset-4 hover:text-texto-2" href={`/${lang}/avaliacoes`}>{d.footer.avaliacoes}</Link>
          </p>
          <p className="mt-2">
            <a className="underline underline-offset-4 hover:text-texto-2" href={GITHUB} target="_blank" rel="noopener noreferrer">
              {d.footer.github}
              <span className="sr-only"> {d.footer.novoSeparador}</span>
            </a>
          </p>
        </div>
      </footer>
    </>
  );
}
