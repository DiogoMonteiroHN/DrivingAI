import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { protecao } from "@/lib/protecao-link";
import { caminhoSeguinte } from "@/lib/seguinte";
import { supabaseConfigurado } from "@/lib/supabase";
import { Cabecalho } from "../cabecalho";
import { FormularioEntrar } from "./formulario";

export default async function Entrar({ params, searchParams }: PageProps<"/[lang]/entrar">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const q = await searchParams;
  const seguinte = caminhoSeguinte(lang, typeof q.seguinte === "string" ? q.seguinte : null);
  const t = d.conta.entrar;
  return (
    <>
      <Cabecalho lang={lang} d={d} atual="entrar" />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        {q.erro === "link" && <p role="alert" className="text-vermelho-dado">{t.erroLink}</p>}
        {supabaseConfigurado() ? (
          <>
            <p className="text-lg text-texto-2">{t.texto}</p>
            <FormularioEntrar lang={lang} seguinte={seguinte} chaveSite={protecao().chaveSite}
              t={{ ...t, ...d.conta.protecao, erro: d.conta.ligar.erro, indisponivel: d.conta.indisponivel }} />
            <p className="text-texto-2">
              {t.semConta} <Link className="underline" href={`/${lang}/registo`}>{t.criar}</Link>
            </p>
          </>
        ) : (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        )}
      </main>
    </>
  );
}
