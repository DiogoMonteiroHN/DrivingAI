import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { deltaMs, idPista, segundosSemSinal, tempoVolta } from "@/lib/tempos";
import { Cabecalho } from "../../cabecalho";
import { NavConta } from "../navegacao";

type Desafio = {
  pista: string;
  carro: string;
  condicao: string;
  voltas: number;
  melhor_ms: number;
  ideal_ms: number | null;
  margem_ms: number | null;
  curva: number | null;
  curva_perda_ms: number | null;
  curva_sessao: string | null;
};

// Desafios (PLANO §4.16): onde o piloto tem mais margem para melhorar, só com dados medidos.
export default async function Desafios({ params }: PageProps<"/[lang]/conta/desafios">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const sep = SEP_DECIMAL[lang];
  const t = d.conta.desafios;
  const conta = await exigirConta(lang, `/${lang}/conta/desafios`);
  let lista: Desafio[] = [];
  let falhou = false;
  if (conta) {
    const { data, error } = await conta.supabase.rpc("meus_desafios");
    falhou = !!error;
    lista = (data ?? []) as Desafio[];
  }
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const pista = (p: string) => {
    const id = idPista(p);
    return id === null ? p : d.conta.sessoes.pistaId.replace("{id}", String(id));
  };
  // Como nas tabelas do site: segundos com milésimas ("0,700" / "0.700").
  const segundos = (ms: number) => segundosSemSinal(ms, sep);
  const comCarro = new Set(lista.map((x) => x.carro)).size > 1;
  const UUID = /^[0-9a-f-]{36}$/;
  const topo = lista.find((x) => x.margem_ms !== null && x.margem_ms > 0) ?? null;
  return (
    <>
      <Cabecalho lang={lang} d={d} atual="conta" />
      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-5 py-14">
        <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        <NavConta lang={lang} atual="desafios" t={d.conta.nav} />
        <p className="text-texto-2">{t.texto}</p>
        {!conta ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : falhou ? (
          <p role="alert">{t.erro}</p>
        ) : lista.length === 0 ? (
          <p className="text-lg text-texto-2">{t.nenhum}</p>
        ) : (
          <>
            {topo && (
              <section aria-labelledby="topo" className="rounded-lg border border-linha bg-superficie p-5">
                <h2 id="topo" className="text-texto-3">{t.maiorEspaco}</h2>
                <p className="mt-1 text-xl">
                  {t.frase
                    .replace("{pista}", `${pista(topo.pista)} (${(condicoes[topo.condicao] ?? topo.condicao).toLowerCase()})`)
                    .replace("{s}", segundos(topo.margem_ms ?? 0))}
                  {topo.curva !== null && topo.curva_perda_ms !== null && (
                    <> {t.fraseCurva.replace("{n}", String(topo.curva)).replace("{s}", segundos(topo.curva_perda_ms))}</>
                  )}
                </p>
              </section>
            )}
            <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
              <table className="w-full text-left">
                <caption className="sr-only">{t.titulo}</caption>
                <thead>
                  <tr className="border-b border-linha-forte text-sm text-texto-3">
                    <th scope="col" className="p-2">{t.pista}</th>
                    {comCarro && <th scope="col" className="p-2">{t.carro}</th>}
                    <th scope="col" className="p-2">{t.condicao}</th>
                    <th scope="col" className="p-2 text-right">{t.melhor}</th>
                    <th scope="col" className="p-2 text-right">{t.ideal}</th>
                    <th scope="col" className="p-2 text-right">{t.margem}</th>
                    <th scope="col" className="p-2">{t.curva}</th>
                    <th scope="col" className="p-2 text-right">{t.voltas}</th>
                  </tr>
                </thead>
                <tbody>
                  {lista.map((x) => (
                    <tr key={`${x.pista}|${x.carro}|${x.condicao}`} className="border-b border-linha">
                      <th scope="row" className="p-2 font-normal">{pista(x.pista)}</th>
                      {comCarro && <td className="p-2">{x.carro}</td>}
                      <td className="p-2">{condicoes[x.condicao] ?? x.condicao}</td>
                      <td className="p-2 text-right font-titulo tabular-nums">{tempoVolta(x.melhor_ms, sep)}</td>
                      <td className="p-2 text-right font-titulo tabular-nums text-roxo">{tempoVolta(x.ideal_ms, sep)}</td>
                      <td className="p-2 text-right tabular-nums">{x.margem_ms === null ? "—" : x.margem_ms === 0 ? `0${sep}000` : deltaMs(x.margem_ms, sep)}</td>
                      <td className="p-2">
                        {x.curva === null || x.curva_perda_ms === null ? (
                          "—"
                        ) : x.curva_sessao && UUID.test(x.curva_sessao) ? (
                          <Link href={`/${lang}/conta/sessoes/${x.curva_sessao}`} className="underline">
                            {t.curvaPerda.replace("{n}", String(x.curva)).replace("{s}", deltaMs(x.curva_perda_ms, sep))}
                          </Link>
                        ) : (
                          t.curvaPerda.replace("{n}", String(x.curva)).replace("{s}", deltaMs(x.curva_perda_ms, sep))
                        )}
                      </td>
                      <td className="p-2 text-right tabular-nums">{x.voltas}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
        <p className="text-sm text-texto-3">{t.nota}</p>
      </main>
    </>
  );
}
