import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { corpoJwt, sessaoRecente } from "@/lib/apagar-conta";
import { exigirConta } from "@/lib/conta";
import { ERROS_EXPORTAR } from "@/lib/exportar";
import { Cartao } from "../../_painel/blocos";

// Exportar os meus dados (RGPD art. 15/20): o que entra, o que não entra e três ficheiros
// (tudo em JSON, as voltas em CSV, links curtos para a telemetria e os clips). Quem junta os
// dados é a base de dados (`exportar_meus_dados`), só do próprio.
export default async function Exportar({ params, searchParams }: PageProps<"/[lang]/conta/exportar">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.conta.exportar;
  const q = await searchParams;
  const aqui = `/${lang}/conta/exportar`;
  const conta = await exigirConta(lang, aqui);
  let recente = false;
  if (conta) {
    const { data } = await conta.supabase.auth.getSession();
    recente = sessaoRecente(corpoJwt(data.session?.access_token).amr, new Date().getTime());
  }
  const erros = t.erros as Record<string, string>;
  const erro = typeof q.erro === "string" && (ERROS_EXPORTAR as readonly string[]).includes(q.erro) ? erros[q.erro] : null;
  const botao = "min-h-11 w-full cursor-pointer rounded-lg bg-botao px-4 text-left text-white sm:w-fit";
  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-5">
      <h1 className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-lg text-texto-2">{t.intro}</p>
      {erro && <p role="alert" className="border-l-4 border-vermelho-dado p-3">{erro}</p>}
      {!conta ? (
        <p role="alert">{d.conta.indisponivel}</p>
      ) : (
        <>
          <Cartao titulo={t.entraTitulo} idTitulo="entra">
            <ul className="list-disc pl-6 text-texto-2">{t.entra.map((x) => <li key={x}>{x}</li>)}</ul>
          </Cartao>
          <Cartao titulo={t.foraTitulo} idTitulo="fora">
            <ul className="list-disc pl-6 text-texto-2">{t.fora.map((x) => <li key={x}>{x}</li>)}</ul>
          </Cartao>
          {!recente ? (
            <Cartao titulo={t.reentrarTitulo} idTitulo="reentrar">
              <p>{t.reentrar}</p>
              <Link href={`/${lang}/entrar?seguinte=${encodeURIComponent(aqui)}`}
                className="inline-flex min-h-11 w-fit items-center rounded-lg bg-botao px-4 text-white">
                {t.reentrarBotao}
              </Link>
            </Cartao>
          ) : (
            <Cartao titulo={t.descarregarTitulo} idTitulo="descarregar">
              {(["json", "csv", "links"] as const).map((formato) => (
                <form key={formato} method="post" action={`/${lang}/conta/exportar/ficheiro`} className="flex flex-col gap-1">
                  <input type="hidden" name="formato" value={formato} />
                  <button type="submit" className={botao}>{(t.formatos as Record<string, string>)[formato]}</button>
                  <p className="text-sm text-texto-3">{(t.formatosAjuda as Record<string, string>)[formato]}</p>
                </form>
              ))}
              <p className="text-sm text-texto-3">{t.limite}</p>
            </Cartao>
          )}
        </>
      )}
    </div>
  );
}
