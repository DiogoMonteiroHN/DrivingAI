import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { caminhoSeguinte } from "@/lib/seguinte";
import { Cabecalho } from "../../cabecalho";
import { confirmarEntrada } from "./acoes";

// Página do link do e-mail: só mostra o botão "Continuar" (a sessão nasce no POST).
export default async function Confirmar({ params, searchParams }: PageProps<"/[lang]/auth/confirmar">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const q = await searchParams;
  const hash = typeof q.token_hash === "string" ? q.token_hash.slice(0, 200) : "";
  const seguinte = caminhoSeguinte(lang, typeof q.seguinte === "string" ? q.seguinte : null);
  const t = d.conta.entrar;
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <p className="text-lg text-texto-2">{t.continuarTexto}</p>
        <form action={confirmarEntrada}>
          <input type="hidden" name="lang" value={lang} />
          <input type="hidden" name="token_hash" value={hash} />
          <input type="hidden" name="seguinte" value={seguinte} />
          <button type="submit" className="min-h-11 bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white">
            {t.continuar}
          </button>
        </form>
      </main>
    </>
  );
}
