import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { lerIdSetup } from "@/lib/biblioteca";
import { rotuloCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { sessaoDoPedido } from "@/lib/conta";
import { ondeEntrar } from "@/lib/segundo-passo";
import { criarClienteAnonimo } from "@/lib/supabase-cliente";
import { Importar, type Base } from "./importar";

// Setups em ficheiro .json (2.8): importar para comparar ou partilhar. O F1 25 não lê
// ficheiros de setup externos: a página di-lo logo no início. Os .sto do iRacing não se
// leem (formato do iRacing, sem documentação pública): a página avisa e o servidor recusa-os.

export async function generateMetadata({ params }: PageProps<"/[lang]/biblioteca/ficheiro">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const d = await getDictionary(lang);
  return { title: d.biblioteca.ficheiro.titulo };
}

const ERROS = ["vazio", "grande", "json", "sto", "formato", "jogo", "regras", "limite", "erro"] as const;

export default async function FicheiroSetup({ params, searchParams }: PageProps<"/[lang]/biblioteca/ficheiro">) {
  const { lang } = await params;
  const q = await searchParams;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.biblioteca.ficheiro;
  const supabase = criarClienteAnonimo();
  const sessao = await sessaoDoPedido();
  // Comparar com um setup da biblioteca (?com=<id>): só os valores e o que a página pública mostra.
  const com = lerIdSetup(q.com);
  let base: Base | null = null;
  if (supabase && com) {
    const { data } = await supabase.rpc("setup_publico", { sid: com }).maybeSingle();
    const s = data as { id: string; autor: string | null; jogo: string; carro: string; pista: string; condicao: string; valores: unknown } | null;
    if (s) {
      const condicoes = d.conta.progresso.condicoes as Record<string, string>;
      base = {
        id: s.id,
        nome: t.daBiblioteca.replace("{autor}", s.autor ?? "—"),
        descricao: [rotuloCarro(s.carro, lang, s.jogo), rotuloPista(s.pista, d.conta.sessoes.pistaId, lang, s.jogo), condicoes[s.condicao] ?? s.condicao].join(" · "),
        valores: s.valores,
      };
    }
  }
  const erro = (ERROS as readonly string[]).includes(String(q.erro)) ? (q.erro as (typeof ERROS)[number]) : null;
  const aqui = `/${lang}/biblioteca/ficheiro${base ? `?com=${base.id}` : ""}`;
  return (
    <main className="mx-auto flex w-full max-w-4xl flex-col gap-5 p-6">
      <Link href={base ? `/${lang}/biblioteca/${base.id}` : `/${lang}/biblioteca`} className="w-fit underline">
        {base ? t.voltarSetup : d.biblioteca.voltar}
      </Link>
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-lg text-texto-2">{t.intro}</p>
      <p role="note" className="border-l-4 border-cobre p-3">{t.avisoJogo}</p>
      <p role="note" className="border-l-4 border-cobre p-3">{t.avisoIracing}</p>
      <section id="importar" aria-labelledby="importar-titulo" className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-5 shadow-cartao">
        <h2 id="importar-titulo" className="font-titulo text-2xl font-bold">{t.importarTitulo}</h2>
        <p className="text-texto-2">{t.soF1}</p>
        {erro && <p role="alert" className="text-vermelho-dado">{t.erros[erro]}</p>}
        {!sessao || sessao.falta ? (
          <p>
            <Link href={ondeEntrar(lang, sessao, aqui)} className="underline">{t.entrar}</Link>
          </p>
        ) : (
          <Importar
            lang={lang}
            base={base}
            sep={SEP_DECIMAL[lang]}
            t={t}
            tipos={d.biblioteca.tipos as Record<string, string>}
            verificacao={d.biblioteca.verificacao as Record<string, string>}
            nomes={d.biblioteca.nomesValores as Record<string, string>}
          />
        )}
      </section>
      <section aria-labelledby="formato-titulo" className="flex flex-col gap-2">
        <h2 id="formato-titulo" className="font-titulo text-2xl font-bold">{t.formatoTitulo}</h2>
        <p className="text-texto-2">{t.formato}</p>
        <p className="text-texto-2">{t.exportarOnde}</p>
      </section>
    </main>
  );
}
