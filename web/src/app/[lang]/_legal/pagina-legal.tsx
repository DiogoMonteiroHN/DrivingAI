import Link from "next/link";
import type { ReactNode } from "react";
import type { Locale } from "@/i18n/config";
import type { Dictionary } from "@/i18n/dictionaries";
import { type DocLegal, TEXTOS_LEGAIS } from "@/legal";
import { preencher, VERSAO_LEGAL } from "@/legal/tipos";
import { dadosEmpresa } from "@/lib/empresa";
import { Cabecalho } from "../cabecalho";

const ORDEM: DocLegal[] = ["termos", "privacidade", "cookies"];

/** Uma página legal (Termos, Privacidade ou Cookies), com os dados da empresa preenchidos (ou marcadores visíveis enquanto faltarem). */
export async function PaginaLegal({ lang, d, doc, extra }: { lang: Locale; d: Dictionary; doc: DocLegal; extra?: ReactNode }) {
  const t = TEXTOS_LEGAIS[lang];
  const dados = await dadosEmpresa();
  const f = (s: string) => preencher(s, dados, t.marcadores);
  const documento = t[doc];
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-3xl flex-1 flex-col gap-6 px-5 py-10">
        <header className="flex flex-col gap-2">
          <h1 className="font-titulo text-4xl font-bold">{documento.titulo}</h1>
          <p className="text-lg text-texto-2">{documento.resumo}</p>
          <p className="text-sm text-texto-3">{t.versao.replace("{VERSAO}", VERSAO_LEGAL)}</p>
        </header>
        {documento.secoes.map((s) => (
          <section key={s.t} className="flex flex-col gap-3">
            <h2 className="font-titulo text-2xl font-bold">{s.t}</h2>
            {s.p.map((b, i) =>
              Array.isArray(b) ? (
                <ul key={i} className="flex list-disc flex-col gap-2 pl-6">
                  {b.map((item) => <li key={item}>{f(item)}</li>)}
                </ul>
              ) : (
                <p key={i}>{f(b)}</p>
              ),
            )}
          </section>
        ))}
        {extra}
        <nav aria-label={t.nav.rotulo} className="flex flex-wrap gap-x-5 gap-y-2 border-t border-linha pt-5 text-sm">
          {ORDEM.filter((x) => x !== doc).map((x) => (
            <Link key={x} href={`/${lang}/${x}`} className="min-h-11 py-3 underline">{t.nav[x]}</Link>
          ))}
          <LivroReclamacoes d={d} />
        </nav>
      </main>
    </>
  );
}

/** Livro de Reclamações Eletrónico (obrigatório para quem vende em Portugal; o nome não se traduz). */
function LivroReclamacoes({ d }: { d: Dictionary }) {
  return (
    <a href="https://www.livroreclamacoes.pt" target="_blank" rel="noopener noreferrer" lang="pt" className="inline-flex min-h-11 items-center underline underline-offset-4 hover:text-texto-2">
      Livro de Reclamações<span className="sr-only"> {d.footer.novoSeparador}</span>
    </a>
  );
}

/** Ligações para os documentos legais (rodapé). */
export function LigacoesLegais({ lang, d }: { lang: Locale; d: Dictionary }) {
  const t = TEXTOS_LEGAIS[lang];
  return (
    <nav aria-label={t.nav.rotulo} className="mt-2 flex flex-wrap gap-x-4">
      {ORDEM.map((x) => (
        <Link key={x} href={`/${lang}/${x}`} className="inline-flex min-h-11 items-center underline underline-offset-4 hover:text-texto-2">{t.nav[x]}</Link>
      ))}
      <LivroReclamacoes d={d} />
    </nav>
  );
}
