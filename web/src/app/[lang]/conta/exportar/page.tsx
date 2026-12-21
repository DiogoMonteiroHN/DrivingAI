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
  let paginas: Record<string, number> = { conta: 1, voltas: 0, conversas: 0, ficheiros: 1 };
  if (conta) {
    const [{ data }, resumo] = await Promise.all([conta.supabase.auth.getSession(), conta.supabase.rpc("exportar_resumo")]);
    recente = sessaoRecente(corpoJwt(data.session?.access_token).amr, new Date().getTime());
    const r = resumo.data as Record<string, unknown> | null;
    const n = (k: string) => (typeof r?.[k] === "number" ? Math.max(0, Math.min(r[k] as number, 2000)) : 0);
    paginas = { conta: 1, voltas: n("voltas"), conversas: n("conversas"), ficheiros: Math.max(1, n("ficheiros")) };
  }
  const erros = t.erros as Record<string, string>;
  const erro = typeof q.erro === "string" && (ERROS_EXPORTAR as readonly string[]).includes(q.erro) ? erros[q.erro] : null;
  const botao = "min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white";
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
              {(["conta", "voltas", "conversas", "ficheiros"] as const).filter((parte) => paginas[parte] > 0).map((parte) => (
                <section key={parte} aria-labelledby={`parte-${parte}`} className="flex flex-col gap-2">
                  <h3 id={`parte-${parte}`} className="font-semibold">{(t.partes as Record<string, string>)[parte]}</h3>
                  <p className="text-sm text-texto-3">{(t.partesAjuda as Record<string, string>)[parte]}</p>
                  <div className="flex flex-wrap gap-2">
                    {Array.from({ length: paginas[parte] }, (_, i) => (parte === "voltas" ? ["json", "csv"] : [parte === "ficheiros" ? "links" : "json"]).map((formato) => (
                      <form key={`${i}-${formato}`} method="post" action={`/${lang}/conta/exportar/ficheiro`}>
                        <input type="hidden" name="formato" value={formato} />
                        <input type="hidden" name="parte" value={parte} />
                        <input type="hidden" name="pagina" value={i} />
                        <button type="submit" className={botao}>
                          {paginas[parte] > 1 ? `${t.parte.replace("{n}", String(i + 1))} · ` : ""}{formato.toUpperCase().replace("LINKS", "TXT")}
                        </button>
                      </form>
                    )))}
                  </div>
                </section>
              ))}
              <p className="text-sm text-texto-3">{t.limite}</p>
            </Cartao>
          )}
        </>
      )}
    </div>
  );
}
