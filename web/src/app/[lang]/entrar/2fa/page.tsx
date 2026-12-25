import { notFound, redirect } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { ondeEntrar, sessaoVerificada } from "@/lib/segundo-passo";
import { caminhoSeguinte } from "@/lib/seguinte";
import { supabaseServidor } from "@/lib/supabase";
import { Cabecalho } from "../../cabecalho";
import { Formulario2fa } from "./formulario";

// Segundo passo para quem tem verificação em dois passos (app de autenticação).
export default async function DoisPassos({ params, searchParams }: PageProps<"/[lang]/entrar/2fa">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const q = await searchParams;
  const seguinte = caminhoSeguinte(lang, typeof q.seguinte === "string" ? q.seguinte : null);
  const supabase = await supabaseServidor();
  if (!supabase) notFound();
  const s = await sessaoVerificada(supabase);
  if (!s) redirect(ondeEntrar(lang, s, seguinte));
  // Já verificado, ou conta sem 2FA: nada a fazer aqui. É a mesma conta que manda para cá
  // (exigirSessao), por isso as duas páginas nunca se mandam uma para a outra.
  if (!s.falta) redirect(seguinte);
  const t = d.conta.doisPassos;
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <p id="ajuda-2fa" className="text-lg text-texto-2">{t.texto}</p>
        <Formulario2fa lang={lang} seguinte={seguinte}
          t={{ ...t, sessao: d.conta.ligar.sessao, entrar: d.conta.ligar.entrar, erro: d.conta.ligar.erro, limite: d.conta.ligar.limite }} />
      </main>
    </>
  );
}
