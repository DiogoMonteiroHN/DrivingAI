import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { nivelValido } from "@/lib/licenca";
import { lerCartao } from "./dados";

// Cartão público da licença (passo 2.4/4.3): só aparece se o piloto a tornou pública.
// Mostra o nível, os pontos e os indicadores; nunca a morada, os tempos ou as sessões.
export async function generateMetadata({ params }: PageProps<"/[lang]/piloto/[nome]/licenca">): Promise<Metadata> {
  const { lang, nome } = await params;
  if (!hasLocale(lang)) return {};
  const d = await getDictionary(lang);
  const c = await lerCartao(decodeURIComponent(nome));
  if (!c) return { title: d.cartao.naoPublica, robots: { index: false, follow: false } };
  const nivel = (d.conta.licenca.niveis as Record<string, string>)[nivelValido(c.nivel)];
  const titulo = d.cartao.titulo.replace("{nome}", c.nome_publico);
  const descricao = d.cartao.descricao.replace("{nome}", c.nome_publico).replace("{nivel}", nivel);
  return { title: titulo, description: descricao, openGraph: { title: titulo, description: descricao } };
}

export default async function CartaoLicenca({ params }: PageProps<"/[lang]/piloto/[nome]/licenca">) {
  const { lang, nome } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.licenca;
  const c = await lerCartao(decodeURIComponent(nome));
  if (!c) {
    return (
      <main className="mx-auto flex w-full max-w-2xl flex-col gap-4 p-6">
        <h1 className="font-titulo text-3xl font-bold">{d.cartao.naoPublica}</h1>
        <Link href={`/${lang}`} className="underline">{d.cartao.cta}</Link>
      </main>
    );
  }
  const nivel = (t.niveis as Record<string, string>)[nivelValido(c.nivel)];
  const indicador = (v: number | null) => (v === null ? t.semDados : `${v}/100`);
  const data = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: FUSO[lang] }).format(new Date(c.atualizado_em));
  return (
    <main className="mx-auto flex w-full max-w-2xl flex-col gap-5 p-6">
      <section aria-labelledby="cartao" className="flex flex-col gap-4 rounded-cartao border border-linha bg-superficie p-6 shadow-cartao">
        <p className="text-sm tracking-wide text-texto-3 uppercase">{d.cartao.feitaCom}</p>
        <h1 id="cartao" className="font-titulo text-4xl font-bold">{d.cartao.titulo.replace("{nome}", c.nome_publico)}</h1>
        <p className="font-titulo text-5xl font-bold text-roxo">{nivel}</p>
        <dl className="grid grid-cols-2 gap-4 sm:grid-cols-5">
          {[
            [t.pontos, String(c.pontos)],
            [t.seguranca, indicador(c.seguranca)],
            [t.ritmo, indicador(c.ritmo)],
            [t.consistencia, indicador(c.consistencia)],
            [t.corridasLimpas, String(c.corridas_limpas)],
          ].map(([k, v]) => (
            <div key={k}>
              <dt className="text-sm text-texto-3">{k}</dt>
              <dd className="font-titulo text-2xl tabular-nums">{v}</dd>
            </div>
          ))}
        </dl>
        <p className="text-sm text-texto-3">{d.cartao.atualizada.replace("{data}", data)}</p>
      </section>
      <Link href={`/${lang}`} className="w-fit underline">{d.cartao.cta}</Link>
    </main>
  );
}
