import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { HTML_LANG, hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { protecao } from "@/lib/protecao-link";
import { supabaseServidor } from "@/lib/supabase";
import { Cabecalho } from "../cabecalho";
import { FormularioEmail, FormularioRegisto } from "./formularios";

export const metadata: Metadata = { robots: { index: false, follow: false } };

// Criar conta: 1) e-mail → link; 2) com sessão e sem perfil → perfil e morada (obrigatórios).
export default async function Registo({ params }: PageProps<"/[lang]/registo">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.registo;
  const supabase = await supabaseServidor();
  const { data: u } = supabase ? await supabase.auth.getUser() : { data: { user: null } };
  const user = u.user;
  const { data: perfil } = supabase && user
    ? await supabase.from("profiles").select("id").eq("id", user.id).maybeSingle()
    : { data: null };
  let paises: { code: string; nome: string }[] = [];
  if (supabase && user && !perfil) {
    const { data } = await supabase.from("countries").select("code").eq("estado", "aberto");
    // Nome do país na língua do site (o da tabela é em português).
    const nomes = new Intl.DisplayNames([HTML_LANG[lang]], { type: "region" });
    paises = (data ?? [])
      .map((p: { code: string }) => ({ code: p.code, nome: nomes.of(p.code) ?? p.code }))
      .sort((a, b) => a.nome.localeCompare(b.nome, HTML_LANG[lang]));
  }
  return (
    <>
      <Cabecalho lang={lang} d={d} atual="entrar" />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        {!supabase ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : !user ? (
          <>
            <p className="text-lg text-texto-2">{t.texto}</p>
            <FormularioEmail lang={lang} chaveSite={protecao().chaveSite}
              t={{ ...t.email, ...d.conta.protecao, erro: d.conta.ligar.erro, indisponivel: d.conta.indisponivel }} />
            <p className="text-texto-2">
              {t.jaTens} <Link className="underline" href={`/${lang}/entrar`}>{d.nav.entrar}</Link>
            </p>
          </>
        ) : perfil ? (
          <p className="text-lg">
            {t.feito} <Link className="underline" href={`/${lang}/conta/sessoes`}>{d.nav.conta}</Link>
          </p>
        ) : (
          <>
            <p className="text-lg text-texto-2">{t.textoPerfil}</p>
            {paises.length === 0 ? (
              <p role="alert" className="text-lg">{d.conta.indisponivel}</p>
            ) : (
              <FormularioRegisto lang={lang} paises={paises} hoje={new Date().toISOString().slice(0, 10)}
                t={{ ...t.form, entrar: d.nav.entrar, novoSeparador: d.footer.novoSeparador }} />
            )}
          </>
        )}
      </main>
    </>
  );
}
