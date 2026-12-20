import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { erroValido } from "@/lib/equipa-gestao";
import { entrarEquipa } from "../../conta/minha-equipa/acoes";

export const metadata: Metadata = { robots: { index: false, follow: false } };

// Convite para uma equipa (passo 4.4): mostra a equipa e o dono e pede confirmação.
export default async function ConviteEquipa({ params, searchParams }: PageProps<"/[lang]/equipa/[codigo]">) {
  const { lang, codigo } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.minhaEquipa.convite;
  const q = await searchParams;
  const valido = /^[0-9a-f]{12}$/.test(codigo);
  const conta = await exigirConta(lang, `/${lang}/equipa/${valido ? codigo : ""}`);
  const { data } = conta && valido ? await conta.supabase.rpc("ver_convite_equipa", { p_codigo: codigo }) : { data: null };
  const c = Array.isArray(data) && data.length === 1 ? data[0] as { equipa: string; dono: string; plano_ativo: boolean } : null;
  const erro = erroValido(q.erro);
  return (
    <main className="mx-auto flex w-full max-w-2xl flex-col gap-4 p-6">
      <h1 className="font-titulo text-3xl font-bold">{c ? t.titulo.replace("{equipa}", c.equipa) : t.invalido}</h1>
      {erro && <p role="alert" className="text-vermelho-dado">{(d.conta.minhaEquipa.erros as Record<string, string>)[erro]}</p>}
      {c ? (
        <>
          <p className="text-texto-2">{t.texto.replace("{dono}", c.dono)}</p>
          {!c.plano_ativo ? <p className="border-l-4 border-cobre p-3">{t.planoInativo}</p> : (
          <form action={entrarEquipa}>
            <input type="hidden" name="lang" value={lang} />
            <input type="hidden" name="codigo" value={codigo} />
            <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">{t.entrar}</button>
          </form>
          )}
        </>
      ) : (
        <p className="text-texto-2">{t.invalidoTexto}</p>
      )}
      <Link href={`/${lang}/conta`} className="inline-flex min-h-11 items-center underline">{t.voltar}</Link>
    </main>
  );
}
