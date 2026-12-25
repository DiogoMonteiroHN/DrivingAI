import type { Metadata } from "next";
import { notFound, redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { TEXTOS_LEGAIS } from "@/legal";
import { CAMPO_VERSAO, VERSAO_LEGAL } from "@/legal/tipos";
import { caminhoSeguinte } from "@/lib/seguinte";
import { supabaseServidor } from "@/lib/supabase";
import { Cabecalho } from "../cabecalho";
import { aceitarTermos } from "./acoes";

export const metadata: Metadata = { robots: { index: false, follow: false } };

// Quem tem conta mas ainda não aceitou a versão atual dos Termos e da Política de Privacidade (o
// texto mudou, contas de antes do 4.6, ou a gravação no registo falhou) aceita aqui antes de entrar
// no painel, com uma frase a dizer o que mudou.
export default async function AceitarTermos({ params, searchParams }: PageProps<"/[lang]/aceitar-termos">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const q = await searchParams;
  const seguinte = caminhoSeguinte(lang, typeof q.seguinte === "string" ? q.seguinte : null);
  const supabase = await supabaseServidor();
  if (!supabase) notFound();
  const { data: u } = await supabase.auth.getUser();
  if (!u.user) redirect(`/${lang}/entrar?seguinte=${encodeURIComponent(`/${lang}/aceitar-termos`)}`);
  const d = await getDictionary(lang);
  const t = d.conta.aceitarTermos;
  const f = d.conta.registo.form;
  const ligacao = (caminho: string, texto: string) => (
    <a className="underline" href={`/${lang}/${caminho}`} target="_blank" rel="noopener noreferrer">
      {texto}<span className="sr-only"> {d.footer.novoSeparador}</span>
    </a>
  );
  const [antes, resto = ""] = f.aceito.split("{termos}");
  const [meio, depois = ""] = resto.split("{privacidade}");
  return (
    <>
      <Cabecalho lang={lang} d={d} atual="conta" />
      <main className="mx-auto flex w-full max-w-2xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <p className="text-lg text-texto-2">{t.texto}</p>
        <p>{TEXTOS_LEGAIS[lang].mudou}</p>
        {q.erro === "falta" && <p role="alert" className="text-vermelho-dado">{t.falta}</p>}
        {q.erro === "guardar" && <p role="alert" className="text-vermelho-dado">{t.erro}</p>}
        <form action={aceitarTermos} className="flex flex-col gap-4">
          <input type="hidden" name="lang" value={lang} />
          <input type="hidden" name="seguinte" value={seguinte} />
          <input type="hidden" name={CAMPO_VERSAO} value={VERSAO_LEGAL} />
          <label className="flex items-start gap-3">
            <input type="checkbox" name="aceito" value="1" required className="mt-1 size-5 shrink-0" />
            <span>{antes}{ligacao("termos", f.termos)}{meio}{ligacao("privacidade", f.privacidade)}{depois}</span>
          </label>
          <button type="submit" className="min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white">
            {t.continuar}
          </button>
        </form>
      </main>
    </>
  );
}
