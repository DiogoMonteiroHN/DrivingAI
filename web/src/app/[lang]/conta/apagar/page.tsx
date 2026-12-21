import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { corpoJwt, ERROS_APAGAR, sessaoRecente } from "@/lib/apagar-conta";
import { exigirConta } from "@/lib/conta";
import { Cartao } from "../../_painel/blocos";
import { apagarConta } from "./acoes";

// Apagar a conta (RGPD): explica o que se apaga e o que a lei obriga a guardar, mostra o
// que acontece às equipas e à subscrição e pede o nome público escrito. Só com uma entrada
// recente (15 min). Quem apaga é a função `apagar-conta` (servidor), nunca esta página.
type Resumo = {
  nome_publico: string | null;
  equipas: { nome: string; passa_para: string | null }[];
  subscricao: { plano: string; estado: string } | null;
};

export default async function ApagarConta({ params, searchParams }: PageProps<"/[lang]/conta/apagar">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.apagar;
  const q = await searchParams;
  const aqui = `/${lang}/conta/apagar`;
  const conta = await exigirConta(lang, aqui);
  let resumo: Resumo | null = null;
  let recente = false;
  if (conta) {
    const [r, s] = await Promise.all([conta.supabase.rpc("apagar_conta_resumo"), conta.supabase.auth.getSession()]);
    resumo = r.error ? null : (r.data as Resumo | null);
    recente = sessaoRecente(corpoJwt(s.data.session?.access_token).amr, new Date().getTime());
  }
  const erros = t.erros as Record<string, string>;
  const erro = typeof q.erro === "string" && (ERROS_APAGAR as readonly string[]).includes(q.erro) ? erros[q.erro] : null;
  const nomes = d.conta.plano.nomes as Record<string, string>;
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-lg text-texto-2">{t.intro}</p>
      {erro && <p role="alert" className="border-l-4 border-vermelho-dado p-3">{erro}</p>}
      {!conta || !resumo ? (
        <p role="alert">{d.conta.indisponivel}</p>
      ) : (
        <>
          <Cartao titulo={t.apagaTitulo} idTitulo="apaga">
            <ul className="list-disc pl-6 text-texto-2">
              {t.apaga.map((x) => <li key={x}>{x}</li>)}
            </ul>
          </Cartao>
          <Cartao titulo={t.ficaTitulo} idTitulo="fica">
            <ul className="list-disc pl-6 text-texto-2">
              {t.fica.map((x) => <li key={x}>{x}</li>)}
            </ul>
          </Cartao>
          {resumo.subscricao && (
            <Cartao titulo={t.subscricaoTitulo} idTitulo="subscricao">
              <p>{t.subscricao.replace("{plano}", nomes[resumo.subscricao.plano] ?? resumo.subscricao.plano)}</p>
            </Cartao>
          )}
          {resumo.equipas.length > 0 && (
            <Cartao titulo={t.equipasTitulo} idTitulo="equipas">
              <ul className="list-disc pl-6">
                {resumo.equipas.map((e) => (
                  <li key={e.nome}>
                    {e.passa_para
                      ? t.equipaPassa.replace("{equipa}", e.nome).replace("{nome}", e.passa_para)
                      : t.equipaApagada.replace("{equipa}", e.nome)}
                  </li>
                ))}
              </ul>
            </Cartao>
          )}
          {!recente ? (
            <Cartao titulo={t.reentrarTitulo} idTitulo="reentrar">
              <p>{t.reentrar}</p>
              <Link href={`/${lang}/entrar?seguinte=${encodeURIComponent(aqui)}`}
                className="inline-flex min-h-11 w-fit items-center rounded-lg bg-botao px-4 text-white">
                {t.reentrarBotao}
              </Link>
            </Cartao>
          ) : (
            <Cartao titulo={t.confirmarTitulo} idTitulo="confirmar">
              <form action={apagarConta} className="flex flex-col gap-3">
                <input type="hidden" name="lang" value={lang} />
                <label htmlFor="confirmacao">
                  {resumo.nome_publico ? t.confirmarNome.replace("{nome}", resumo.nome_publico) : t.confirmarPalavra}
                </label>
                <input id="confirmacao" name="confirmacao" type="text" required maxLength={80} autoComplete="off"
                  autoCapitalize="none" spellCheck={false} aria-label={t.campo}
                  className="min-h-11 rounded-lg border border-linha-forte bg-fundo px-3" />
                <p className="text-sm text-texto-3">{t.demora}</p>
                <button type="submit"
                  className="min-h-11 w-fit cursor-pointer rounded-lg border-2 border-vermelho-dado px-4 font-bold text-vermelho-dado">
                  {t.botao}
                </button>
              </form>
            </Cartao>
          )}
        </>
      )}
    </div>
  );
}
