import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale, HTML_LANG, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { lerAvaliacoesPublicas, lerResumoAvaliacoes } from "@/lib/avaliacao";
import { rotuloPista } from "@/lib/pistas";
import { supabaseServidor } from "@/lib/supabase";
import { tempoVolta } from "@/lib/tempos";
import { Cabecalho } from "../cabecalho";

// Avaliações no site (4.10, PLANO §4.26): só as que o piloto autorizou à parte e o Super
// Admin reviu (avaliacoes_publicas), exatamente como foram guardadas, com o nome público. A
// média é de TODAS as avaliações, calculada pela base de dados. Sem pixéis (não está na lista
// de páginas com pixéis).
export async function generateMetadata({ params }: PageProps<"/[lang]/avaliacoes">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const d = await getDictionary(lang);
  return { title: d.publico.avaliacoes.titulo, description: d.publico.avaliacoes.intro };
}

export default async function AvaliacoesPublicas({ params }: PageProps<"/[lang]/avaliacoes">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.publico.avaliacoes;
  const sep = SEP_DECIMAL[lang];
  const supabase = await supabaseServidor();
  const [l, r] = supabase
    ? await Promise.all([supabase.rpc("avaliacoes_publicas"), supabase.rpc("avaliacoes_resumo")])
    : [null, null];
  const lista = lerAvaliacoesPublicas(l?.data);
  const resumo = lerResumoAvaliacoes(r?.data);
  const falhou = !supabase || !!l?.error || !!r?.error || !resumo;
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const mes = new Intl.DateTimeFormat(HTML_LANG[lang], { month: "long", year: "numeric", timeZone: "UTC" });
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-3xl flex-1 flex-col gap-6 px-5 py-10">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <p className="text-lg text-texto-2">{t.intro}</p>
        {falhou ? (
          <p role="alert">{t.erro}</p>
        ) : resumo.total === 0 || resumo.media === null ? (
          <p>{t.semAvaliacoes}</p>
        ) : (
          <>
            <p className="text-lg font-semibold">
              {t.media
                .replace("{media}", resumo.media.toFixed(1).replace(".", sep))
                .replace("{total}", String(resumo.total))
                .replace("{palavra}", resumo.total === 1 ? t.uma : t.varias)}
            </p>
            {lista.length === 0 ? (
              <p>{t.semPublicadas}</p>
            ) : (
              <>
              <p className="text-sm text-texto-3">
                {(resumo.publicadas > lista.length ? t.publicadasMais : t.publicadas)
                  .replace("{n}", String(resumo.publicadas)).replace("{mostradas}", String(lista.length))}
              </p>
              <ul className="flex flex-col gap-4">
                {lista.map((a, i) => (
                  <li key={i} className="flex flex-col gap-2 border border-linha p-5">
                    <p className="flex flex-wrap items-baseline gap-x-3">
                      <span aria-hidden className="text-cobre">{"★".repeat(a.estrelas)}<span className="text-texto-3">{"☆".repeat(5 - a.estrelas)}</span></span>
                      <span className="sr-only">{t.estrelas.replace("{n}", String(a.estrelas))}</span>
                      <span className="font-semibold">{a.nome_publico}</span>
                      <span className="text-sm text-texto-3">{mes.format(new Date(`${a.mes}T00:00:00Z`))}</span>
                    </p>
                    {a.frase && <blockquote className="text-lg break-words whitespace-pre-line">{a.frase}</blockquote>}
                    {a.melhoria && (
                      <p className="text-sm text-texto-2">
                        {t.melhoria
                          .replace("{pista}", `${rotuloPista(a.melhoria.pista, d.conta.sessoes.pistaId, lang)} (${(condicoes[a.melhoria.condicao] ?? a.melhoria.condicao).toLowerCase()})`)
                          .replace("{antes}", tempoVolta(a.melhoria.antes_ms, sep))
                          .replace("{agora}", tempoVolta(a.melhoria.agora_ms, sep))}
                      </p>
                    )}
                  </li>
                ))}
              </ul>
              </>
            )}
          </>
        )}
        <section aria-labelledby="como" className="flex flex-col gap-3">
          <h2 id="como" className="font-titulo text-2xl font-bold">{t.comoTitulo}</h2>
          <ul className="flex list-disc flex-col gap-2 pl-6 text-texto-2">
            {(t.como as string[]).map((p) => <li key={p}>{p}</li>)}
          </ul>
        </section>
      </main>
    </>
  );
}
