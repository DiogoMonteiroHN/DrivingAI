import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { condicaoDaSessao } from "@/lib/biblioteca";
import { exigirConta } from "@/lib/conta";
import { ondeMaisPerco } from "@/lib/duelo";
import { tracadoDaPista } from "@/lib/pista-real";
import { rotuloCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { idPista, tempoVolta } from "@/lib/tempos";
import { carregarComparacao, type VoltaAberta } from "@/lib/voltas-abertas-dados";
import pistasOsm from "../../../../../../public/dados/pistas-osm.json";
import { Cartao } from "../../../_painel/blocos";
import { fraseResumo, GraficoTracos, MapaDuelo, TabelaDuelo } from "../../../conta/equipa/duelo/vistas";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

// Uma volta aberta comparada, curva a curva, com a minha melhor volta válida na mesma pista e
// carro (2.8). Os gráficos e a tabela são os do duelo da equipa, com o autor no lugar do colega.
export default async function VoltaAbertaPage({ params }: PageProps<"/[lang]/biblioteca/voltas/[id]">) {
  const { lang, id: pedido } = await params;
  const id = pedido.toLowerCase();
  if (!hasLocale(lang) || !UUID.test(id)) notFound();
  const d = await getDictionary(lang);
  const t = d.biblioteca.voltas;
  const td: Record<string, string> = { ...(d.conta.duelo as unknown as Record<string, string>), numeracao: t.numeracao, numeracaoPropria: t.numeracaoPropria };
  const sep = SEP_DECIMAL[lang];
  const conta = await exigirConta(lang, `/${lang}/biblioteca/voltas/${id}`);
  const voltar = <Link href={`/${lang}/biblioteca/voltas`} className="w-fit underline">{t.voltar}</Link>;
  if (!conta) {
    return <main className="mx-auto flex w-full max-w-5xl flex-col gap-5 p-6">{voltar}<p>{d.conta.indisponivel}</p></main>;
  }
  const { data, error } = await conta.supabase.rpc("volta_aberta", { p_volta: id }).maybeSingle();
  const aberta = (data as VoltaAberta | null) ?? null;
  if (error || !aberta) {
    return (
      <main className="mx-auto flex w-full max-w-5xl flex-col gap-5 p-6">
        {voltar}
        <h1 className="font-titulo text-3xl font-bold">{t.naoExiste}</h1>
      </main>
    );
  }
  const r = await carregarComparacao(conta.supabase, conta.user.id, aberta);
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const c = condicaoDaSessao({ inicio: aberta.condicao });
  const titulo = [rotuloPista(aberta.pista, d.conta.sessoes.pistaId, lang, aberta.jogo), rotuloCarro(aberta.carro, lang, aberta.jogo), c ? condicoes[c] ?? c : null]
    .filter(Boolean).join(" · ");
  const curvaLonga = d.conta.sessoes.curvas.curvaLonga;
  const autor = aberta.autor;
  return (
    <main className="mx-auto flex w-full max-w-5xl flex-col gap-5 p-6">
      {voltar}
      <h1 className="font-titulo text-4xl font-bold">{t.tituloVolta.replace("{autor}", autor)}</h1>
      <p className="text-lg text-texto-2">{titulo}</p>
      {r === "semMinha" ? <p className="text-lg text-texto-2">{t.semMinha}</p>
        : r === "indisponivel" ? <p role="alert">{td.indisponivel}</p> : (
          <>
            <Cartao titulo={titulo} idTitulo="aberta-resumo">
              <p className="text-lg">{fraseResumo(ondeMaisPerco(r.curvas), r.curvas.filter((x) => x.perdaMs !== null).length, autor, sep, td)}</p>
              <dl className="grid grid-cols-2 gap-3 tabular-nums">
                <div>
                  <dt className="text-sm text-texto-3">{t.tuMelhor}</dt>
                  <dd className="font-titulo text-3xl font-bold">{tempoVolta(r.meuMs, sep)}</dd>
                </div>
                <div>
                  <dt className="text-sm text-texto-3">{autor}</dt>
                  <dd className="font-titulo text-3xl font-bold text-cobre">{tempoVolta(aberta.tempo_ms, sep)}</dd>
                </div>
              </dl>
            </Cartao>
            <Cartao titulo={td.tracosTitulo} idTitulo="aberta-tracos">
              <GraficoTracos pontos={r.pontos} curvas={r.curvas} comprimentoM={r.comprimentoM} colega={autor} t={td}
                curvaCurta={d.conta.sessoes.curvas.curva} />
            </Cartao>
            {r.mapa && (
              <Cartao titulo={td.mapaTitulo} idTitulo="aberta-mapa">
                <MapaDuelo mapa={r.mapa.mapa} curvas={r.curvas} colega={autor} sep={sep} t={td} curvaLonga={curvaLonga} oficiais={r.oficiais}
                  real={tracadoDaPista(pistasOsm, aberta.jogo, idPista(aberta.pista))} osm={d.conta.sessoes.mapa.real} />
              </Cartao>
            )}
            <Cartao titulo={td.tabelaTitulo} idTitulo="aberta-tabela">
              {r.curvas.length === 0 ? <p className="text-texto-2">{td.semCurvas}</p> : (
                <TabelaDuelo curvas={r.curvas} colega={autor} sep={sep} t={td} curvaLonga={curvaLonga} />
              )}
              <p className="text-sm text-texto-3">{r.numeracaoDaSessao ? td.numeracao : td.numeracaoPropria}</p>
            </Cartao>
          </>
        )}
      <p className="text-sm text-texto-3">{t.nota}</p>
    </main>
  );
}
