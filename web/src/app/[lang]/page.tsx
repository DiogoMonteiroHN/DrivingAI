import Link from "next/link";
import { notFound } from "next/navigation";
import { ArrowDown, Check, Download, Gauge, Monitor, Radio } from "lucide-react";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { Cabecalho } from "./cabecalho";
import { LigacoesLegais } from "./_legal/pagina-legal";
import { versaoPublicadaApp } from "@/lib/app-download";
import { caminhoSvg } from "@/lib/inicio-pista";
import { lerPrecosPublicos } from "@/lib/precos";
import { supabaseServidor } from "@/lib/supabase";
import { HTML_LANG } from "@/i18n/config";
import pistasOsm from "../../../public/dados/pistas-osm.json";
import { Pista3d } from "./_inicio/pista-3d";
import { Revelar } from "./_inicio/revelar";
import { Inclinar } from "./_inicio/inclinar";

// Ícone de cada ponto, pela ordem de `features` nos dicionários (voz, análise, ao lado do jogo).
const ICONES = [Radio, Gauge, Monitor];

// Repositório público do projeto.
const GITHUB = "https://github.com/DiogoMonteiroHN/DrivingAI";
const OSM_COPYRIGHT = "https://www.openstreetmap.org/copyright";

// A pista da cena 3D: Spa (traçado real do OpenStreetMap, o ficheiro público do site),
// calculada uma vez por instância do servidor; só o `d` do SVG vai para o browser.
const spa = (pistasOsm.pistas as unknown as { nome: string; lonlat: [number, number][] }[]).find((p) => p.nome === "Spa");
const CAMINHO_SPA = spa ? caminhoSvg(spa.lonlat) : null;

// Plano em destaque na tabela de preços (pela ordem de `inicio.precos.planos`: Grátis, Pro, Equipa).
const DESTAQUE = 1;

export default async function Inicio({ params }: PageProps<"/[lang]">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);

  const t = d.inicio;
  // Instalador da última versão publicada no GitHub Releases; sem versão, o botão leva à beta.
  // Preços do Super Admin (precos_publicos(): só os ativos). Sem resposta: "Preço a anunciar".
  const supabase = await supabaseServidor();
  const [app, lidos] = await Promise.all([
    versaoPublicadaApp(),
    supabase ? supabase.rpc("precos_publicos").then((r) => lerPrecosPublicos(r.error ? null : r.data), () => []) : Promise.resolve([]),
  ]);
  const moeda = new Intl.NumberFormat(HTML_LANG[lang], { style: "currency", currency: "EUR" });
  const valor = (plano: string, periodo: string) => {
    const p = lidos.find((x) => x.plano === plano && x.periodo === periodo);
    return p ? moeda.format(p.valor_cents / 100) : null;
  };
  const botao = "inline-flex min-h-12 items-center justify-center gap-2 bg-botao px-6 font-semibold text-white transition-transform hover:-translate-y-0.5 active:translate-y-0";
  const principal = (extra = "") => app ? (
    <a href={app.url} rel="noopener noreferrer" className={`${botao} ${extra}`}>
      <Download aria-hidden size={20} strokeWidth={1.75} />
      {t.descarregar}
    </a>
  ) : (
    <Link href={`/${lang}/beta`} className={`${botao} ${extra}`}>{t.pedirBeta}</Link>
  );

  return (
    <>
      <Cabecalho lang={lang} d={d} />

      {/* À largura toda do ecrã: a pista em 3D pode sair do contentor sem alargar a página. */}
      <div className="flex flex-1 flex-col overflow-x-clip">
      <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-20 px-5 py-12 sm:gap-28 sm:py-20">
        <section className="grid items-center gap-10 lg:grid-cols-[1.05fr_1fr]">
          <div className="flex flex-col gap-6">
            <p className="font-marca text-lg font-bold text-texto-2 italic">{d.hero.assinatura}</p>
            <h1 className="font-titulo text-4xl leading-[1.05] font-bold text-balance sm:text-6xl">{d.hero.title}</h1>
            <p className="max-w-xl text-lg leading-relaxed text-texto-2">{d.hero.subtitle}</p>
            <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
              {principal()}
              <a href="#precos" className="inline-flex min-h-11 items-center gap-2 font-semibold text-texto-2 underline-offset-4 hover:text-texto hover:underline">
                {t.verPrecos}
                <ArrowDown aria-hidden size={18} strokeWidth={1.75} />
              </a>
            </div>
            <p className="max-w-xl text-sm text-texto-3">
              {app ? t.versao.replace("{versao}", app.versao) : t.emPreparacao}
            </p>
            {app && <p className="max-w-xl text-sm text-texto-3 sm:hidden">{t.soNoPc}</p>}
          </div>

          {/* Cena 3D com o traçado real e, à frente, uma mensagem de rádio como as do engenheiro
              (frase real do catálogo de voz), no estilo do ecrã ao vivo. */}
          <div className="relative">
            {CAMINHO_SPA && <Pista3d d={CAMINHO_SPA} rotulo={t.pista.rotulo} />}
            <figure className={`flex flex-col border border-[#47423b] bg-[#322f2b] text-[#f4efe6] ${CAMINHO_SPA ? "radio-flutua relative -mt-16 ml-auto w-[92%] sm:w-[78%]" : ""}`}>
              <div aria-hidden className="h-2 bg-[repeating-linear-gradient(135deg,#cd1e26_0_12px,#ffffff_12px_24px)]" />
              <div className="flex flex-col gap-4 p-5 sm:p-6">
                <p className="flex items-center gap-2 text-xs font-semibold tracking-[0.12em] text-[#afa698] uppercase">
                  <Radio aria-hidden size={16} strokeWidth={1.75} />
                  {d.hero.radio.etiqueta}
                </p>
                <blockquote className="font-titulo text-2xl leading-tight font-semibold sm:text-3xl">
                  {d.hero.radio.abre}{d.hero.radio.frase}{d.hero.radio.fecha}
                </blockquote>
                <figcaption className="border-t border-[#47423b] pt-3 text-sm text-[#d9d1c4]">{d.hero.radio.nota}</figcaption>
              </div>
            </figure>
            {/* Atribuição do OpenStreetMap (ODbL), sempre visível com o traçado real. */}
            {CAMINHO_SPA && (
              <p className="mt-3 text-right text-xs text-texto-3">
                {t.pista.legenda} · ©{" "}
                <a href={OSM_COPYRIGHT} className="underline" target="_blank" rel="noopener noreferrer">{t.pista.contribuidores}</a>
                {" · "}
                <a href="/dados/pistas-osm.json" className="underline">{t.pista.dados}</a>
              </p>
            )}
          </div>
        </section>

        <section className="border-t border-linha">
          <ul className="flex flex-col">
            {d.features.map((f, i) => {
              const Icone = ICONES[i] ?? Radio;
              return (
                <li key={f.title}>
                  <Revelar atraso={i * 80} className="grid gap-3 border-b border-linha py-8 sm:grid-cols-[4rem_minmax(0,2fr)_minmax(0,3fr)] sm:gap-10">
                    <span aria-hidden className="font-titulo text-3xl font-bold text-texto-3 tabular-nums">{String(i + 1).padStart(2, "0")}</span>
                    <h2 className="flex items-start gap-3 font-titulo text-2xl font-bold">
                      <Icone aria-hidden size={22} strokeWidth={1.75} className="mt-1 shrink-0 text-cobre" />
                      {f.title}
                    </h2>
                    <p className="max-w-prose text-lg leading-relaxed text-texto-2">{f.text}</p>
                  </Revelar>
                </li>
              );
            })}
          </ul>
        </section>

        <section id="precos" aria-labelledby="precos-titulo" className="scroll-mt-8">
          <Revelar className="flex flex-col gap-3">
            <h2 id="precos-titulo" className="font-titulo text-4xl font-bold sm:text-5xl">{t.precos.titulo}</h2>
            <p className="max-w-xl text-lg text-texto-2">{t.precos.intro}</p>
          </Revelar>
          <ul className="mt-10 grid gap-5 lg:grid-cols-3 lg:gap-6">
            {t.precos.planos.map((p, i) => {
              const destaque = i === DESTAQUE;
              return (
                <li key={p.nome} className="flex">
                  <Revelar atraso={i * 100} className="flex w-full">
                    <Inclinar className={`flex w-full flex-col border bg-superficie ${destaque ? "border-texto" : "border-linha"}`}>
                      {destaque && <div aria-hidden className="h-2 bg-[repeating-linear-gradient(135deg,#cd1e26_0_12px,#ffffff_12px_24px)]" />}
                      <div className="flex flex-1 flex-col gap-5 p-6">
                        <div className="flex flex-col gap-1">
                          <div className="flex flex-wrap items-baseline justify-between gap-2">
                            <h3 className="font-titulo text-3xl font-bold">{p.nome}</h3>
                            {destaque && <span className="text-xs font-semibold tracking-[0.12em] text-texto-2 uppercase">{t.precos.destaque}</span>}
                          </div>
                          <p className="text-texto-2">{p.para}</p>
                        </div>
                        <div className="border-y border-linha py-4">
                          {i === 0 ? (
                            <p className="font-titulo text-4xl font-bold tabular-nums">{t.precos.zero}</p>
                          ) : (() => {
                            const id = i === 1 ? "pro" : "equipa";
                            const mensal = valor(id, "mensal");
                            const anual = valor(id, "anual");
                            if (mensal) return (
                              <>
                                <p className="font-titulo text-4xl font-bold tabular-nums">
                                  {mensal}<span className="text-lg font-semibold text-texto-3">{t.precos.mes}</span>
                                </p>
                                {anual && <p className="text-sm text-texto-3">{t.precos.ouAnual.replace("{valor}", anual)}</p>}
                              </>
                            );
                            if (anual) return (
                              <p className="font-titulo text-4xl font-bold tabular-nums">
                                {anual}<span className="text-lg font-semibold text-texto-3">{t.precos.ano}</span>
                              </p>
                            );
                            return (
                              <>
                                <p className="font-titulo text-2xl font-bold">{t.precos.porDefinir}</p>
                                <p className="text-sm text-texto-3">{t.precos.mensalAnual}</p>
                              </>
                            );
                          })()}
                        </div>
                        <ul className="flex flex-1 flex-col gap-3">
                          {p.itens.map((item) => (
                            <li key={item} className="flex items-start gap-3">
                              <Check aria-hidden size={18} strokeWidth={1.75} className="mt-0.5 shrink-0 text-verde" />
                              <span>{item}</span>
                            </li>
                          ))}
                        </ul>
                        {i === 0 && (
                          <Link href={`/${lang}/registo`} className="inline-flex min-h-11 items-center justify-center border border-linha-forte px-4 font-semibold hover:bg-superficie-2">
                            {t.precos.criarConta}
                          </Link>
                        )}
                      </div>
                    </Inclinar>
                  </Revelar>
                </li>
              );
            })}
          </ul>
          <p className="mt-6 max-w-2xl text-sm text-texto-3">{t.precos.nota}</p>
        </section>

        <Revelar>
          <section aria-labelledby="final-titulo" className="flex flex-col items-start gap-5 border-t-4 border-texto pt-10 sm:flex-row sm:items-end sm:justify-between">
            <div className="flex flex-col gap-2">
              <h2 id="final-titulo" className="font-titulo text-3xl font-bold sm:text-4xl">{t.final.titulo}</h2>
              <p className="max-w-xl text-lg text-texto-2">{t.final.texto}</p>
            </div>
            {principal()}
          </section>
        </Revelar>
      </main>
      </div>

      {/* Telemóvel: o botão principal fica sempre à mão, em baixo. Com a app publicada, no
          telemóvel não serve descarregar um instalador de Windows: leva à beta/conta. */}
      <div className="fixed inset-x-0 bottom-0 z-20 border-t border-linha bg-fundo p-3 sm:hidden">
        <Link href={`/${lang}/${app ? "registo" : "beta"}`} className={`${botao} w-full`}>
          {app ? t.precos.criarConta : t.pedirBeta}
        </Link>
      </div>

      <footer className="border-t border-linha pt-6 pb-28 text-sm text-texto-3 sm:pb-6">
        <div className="mx-auto max-w-6xl px-5">
          <p>{d.footer.compat}</p>
          <p className="mt-2">{d.footer.disclaimer}</p>
          <LigacoesLegais lang={lang} d={d} />
          <p className="mt-2 flex flex-wrap gap-x-4">
            <Link className="inline-flex min-h-11 items-center underline underline-offset-4 hover:text-texto-2" href={`/${lang}/primeiros-passos`}>{d.footer.primeirosPassos}</Link>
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
