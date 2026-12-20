import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { linhasProgresso, PERIODOS, periodoValido, type Resumo } from "@/lib/progresso";
import { Cabecalho } from "../../cabecalho";
import { NavConta } from "../navegacao";
import { TabelaProgresso } from "./tabela";

// O progresso do piloto: em cada pista, o período mais recente face ao anterior.
export default async function Progresso({ params, searchParams }: PageProps<"/[lang]/conta/progresso">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const periodo = periodoValido((await searchParams).periodo);
  const d = await getDictionary(lang);
  const t = d.conta.progresso;
  const conta = await exigirConta(lang, `/${lang}/conta/progresso?periodo=${periodo}`);
  let resumos: Resumo[] = [];
  let falhou = false;
  let atrasado = false;
  if (conta) {
    // Voltas novas entram nos resumos agora (só recalcula se faltar alguma).
    const { error: e1 } = await conta.supabase.rpc("atualizar_meu_progresso");
    // Os dois períodos mais recentes de cada pista, carro e condição.
    const { data, error } = await conta.supabase.rpc("meu_progresso", { p_periodo: periodo });
    atrasado = !!e1;
    falhou = !!error;
    resumos = (data ?? []) as Resumo[];
  }
  const linhas = linhasProgresso(resumos);
  return (
    <>
      <Cabecalho lang={lang} d={d} atual="conta" />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <NavConta lang={lang} atual="progresso" t={d.conta.nav} />
        <p className="text-texto-2">{t.texto}</p>
        <nav aria-label={t.periodoRotulo} className="flex flex-wrap gap-2">
          {PERIODOS.map((p) => (
            <Link key={p} href={`/${lang}/conta/progresso?periodo=${p}`} aria-current={p === periodo ? "page" : undefined}
              className={`min-h-11 rounded-full border px-4 py-2.5 text-sm ${p === periodo ? "border-texto bg-texto text-fundo" : "border-linha text-texto-2 hover:text-texto"}`}>
              {t.periodos[p]}
            </Link>
          ))}
        </nav>
        {!conta ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : falhou ? (
          <p role="alert">{t.erro}</p>
        ) : linhas.length === 0 && !atrasado ? (
          <p className="text-lg text-texto-2">{t.nenhum}</p>
        ) : (
          <>
            {atrasado && <p role="status" className="text-texto-2">{t.atrasado}</p>}
            <TabelaProgresso linhas={linhas} periodo={periodo} lang={lang} d={d} />
          </>
        )}
        <p className="text-sm text-texto-3">{t.nota}</p>
      </main>
    </>
  );
}
