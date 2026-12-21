import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { HTML_LANG, hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { JOGOS_BETA, NOME_JOGO_BETA } from "@/lib/beta";
import { codigoConviteBeta, estadoConvite, type EstadoConvite } from "@/lib/beta-convites";
import { exigirConta } from "@/lib/conta";
import { supabaseServidor } from "@/lib/supabase";
import { Cabecalho } from "../../../cabecalho";
import { aceitarConviteBeta, sairParaConvite } from "./acoes";

// Convite para a beta (4.7) a quem ainda não se inscreveu. Sem sessão: criar conta ou entrar
// com o e-mail do convite (o código segue no "seguinte" e volta-se aqui). Com sessão: a base
// de dados diz se o convite serve a esta conta (nunca mostra o e-mail do convite).
// O código está no endereço: a página não é indexada e não manda o endereço a outros sites.
export const metadata: Metadata = { robots: { index: false, follow: false }, referrer: "no-referrer" };

const ERROS = new Set(["geral", "dados"]);

export default async function ConviteBeta({ params, searchParams }: PageProps<"/[lang]/beta/convite/[codigo]">) {
  const { lang, codigo: bruto } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.publico.beta.convite;
  const tb = d.conta.beta;
  const q = await searchParams;
  const codigo = codigoConviteBeta(bruto);
  const aqui = codigo ? `/${lang}/beta/convite/${codigo}` : `/${lang}/beta`;
  const supabase = codigo ? await supabaseServidor() : null;
  const { data: u } = supabase ? await supabase.auth.getUser() : { data: { user: null } };

  let estado: EstadoConvite | null = codigo ? null : "invalido";
  let ate: string | null = null;
  let falhou = false;
  if (codigo && supabase && u.user) {
    // 2FA, perfil (registo por acabar) e Termos: como no resto da conta, a voltar aqui.
    const conta = await exigirConta(lang, aqui);
    if (conta) {
      const { data, error } = await conta.supabase.rpc("ver_convite_beta", { p_codigo: codigo });
      const linha = Array.isArray(data) && data.length === 1 ? (data[0] as { estado: string; acesso_ate: string | null }) : null;
      estado = estadoConvite(linha?.estado);
      ate = linha?.acesso_ate ?? null;
      falhou = !!error || !estado;
    } else falhou = true;
  }
  const erro = typeof q.erro === "string" && ERROS.has(q.erro) ? (t.erros as Record<string, string>)[q.erro] : null;
  const dia = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "long", timeZone: "UTC" }).format(new Date(`${v}T00:00:00Z`));
  const botao = "inline-flex min-h-11 w-fit cursor-pointer items-center rounded-lg bg-botao px-4 text-white";
  const secundario = "inline-flex min-h-11 w-fit cursor-pointer items-center rounded-lg border border-linha-forte px-4";
  const seguinte = encodeURIComponent(aqui);
  const estados = t.estados as Record<string, string>;
  return (
    <>
      <Cabecalho lang={lang} d={d} />
      <main className="mx-auto flex w-full max-w-3xl flex-1 flex-col gap-6 px-5 py-10">
        <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <p className="text-lg text-texto-2">{t.intro}</p>
        {erro && <p role="alert" className="text-vermelho-dado">{erro}</p>}
        {codigo && !supabase ? (
          <p className="text-lg">{d.conta.indisponivel}</p>
        ) : codigo && !u.user ? (
          <>
            <p className="text-lg">{t.semSessao}</p>
            <div className="flex flex-wrap gap-3">
              <Link href={`/${lang}/registo?seguinte=${seguinte}`} className={botao}>{t.criarConta}</Link>
              <Link href={`/${lang}/entrar?seguinte=${seguinte}`} className={secundario}>{t.entrar}</Link>
            </div>
          </>
        ) : falhou ? (
          <p role="alert">{t.erros.geral}</p>
        ) : estado === "valido" ? (
          <form action={aceitarConviteBeta} className="flex flex-col gap-4">
            <input type="hidden" name="lang" value={lang} />
            <input type="hidden" name="codigo" value={codigo ?? ""} />
            {ate && <p className="text-lg">{t.ate.replace("{data}", dia(ate))}</p>}
            <fieldset className="flex flex-col gap-1">
              <legend className="mb-1 font-semibold">{tb.jogos}</legend>
              {JOGOS_BETA.map((j) => (
                <label key={j} className="flex min-h-11 items-center gap-3">
                  <input type="checkbox" name="jogo" value={j} className="size-5" />
                  <span>{NOME_JOGO_BETA[j]}</span>
                </label>
              ))}
            </fieldset>
            <label className="flex flex-col gap-1">
              <span className="font-semibold">{tb.motivo}</span>
              <textarea name="motivo" maxLength={500} rows={3} className="rounded-lg border border-linha-forte bg-fundo p-2" />
              <span className="text-sm text-texto-3">{tb.motivoAjuda}</span>
            </label>
            <label className="flex min-h-11 items-start gap-3">
              <input type="checkbox" name="consinto" value="1" required className="mt-1 size-5" />
              <span>{tb.consentimento}</span>
            </label>
            <button type="submit" className={botao}>{t.aceitar}</button>
          </form>
        ) : (
          <>
            <p role="status" className="text-lg">{estados[estado ?? "invalido"]}</p>
            {estado === "aceite" ? (
              <Link href={`/${lang}/conta/beta`} className={botao}>{t.verBeta}</Link>
            ) : estado === "outro_email" ? (
              <form action={sairParaConvite}>
                <input type="hidden" name="lang" value={lang} />
                <input type="hidden" name="codigo" value={codigo ?? ""} />
                <button type="submit" className={secundario}>{t.sairOutro}</button>
              </form>
            ) : (
              <p>{t.pedir} <Link href={`/${lang}/beta`} className="underline">{d.publico.beta.inscrever}</Link></p>
            )}
          </>
        )}
      </main>
    </>
  );
}
