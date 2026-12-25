import { desenho, type Mapa } from "@/lib/mapa";
import { alinhar, numeracaoReal, projetar, realNoJogo, zonasTravagem, type TracadoReal } from "@/lib/pista-real";
import { AtribuicaoOsm } from "../../../_painel/atribuicao-osm";
import { Cartao } from "../../../_painel/blocos";
import { NumerosMapa } from "../../../_painel/numeros-mapa";

type Textos = {
  titulo: string; texto: string; partida: string; curvaLonga: string; descricao: string;
  textoOficial: string; descricaoOficial: string; comMedidas: string; semMedidas: string;
  travagem: string; travagemDuvidosa: string; curvaReal: string; descricaoReal: string;
  real: { sobreposto: string; naoAlinha: string; emPreparacao: string; semVoltas: string; numeracaoOsm: string; contribuidores: string; dados: string; dadosCurvas: string };
};

/** Mapa da pista com as curvas numeradas (a mesma numeração da tabela curva a curva), as
 *  zonas de travagem da volta e, quando há, o traçado real do OpenStreetMap por baixo. */
export function MapaPista({ escolhido, real, preparar, travagens, duvidosas, oficiais, t }: {
  escolhido: { mapa: Mapa; volta: number } | null;
  real: TracadoReal | null;
  /** A pista está na lista do script (só então se diz "em preparação"). */
  preparar: boolean;
  travagens: { curva: number; travagem_m?: number | null }[];
  /** Curvas onde a travagem desta volta não bate certo com as outras (`separarTravagens`). */
  duvidosas: number[];
  /** Sessão com os números oficiais (`numerosOficiais`): o mapa traz todas as curvas da pista e
   *  aqui vêm as que têm medidas. `null`: a numeração da app, só com as curvas que ela mediu. */
  oficiais: ReadonlySet<number> | null;
  t: Textos;
}) {
  if (!escolhido) return real ? <MapaSoReal real={real} t={t} /> : null;
  const mapa = escolhido.mapa;
  const al = real ? alinhar(mapa.pts, projetar(real.lonlat)) : null;
  const ptsReal = real && al ? realNoJogo(real, al) : null;
  // Já com os números oficiais, os do OpenStreetMap não acrescentam nada.
  const numReal = real && al && !oficiais ? numeracaoReal(mapa, real, al) : new Map<number, number>();
  const zonas = zonasTravagem(mapa, travagens);
  const d = desenho(mapa, 1000, 60, ptsReal ? [ptsReal] : []);
  const volta = String(escolhido.volta);
  const destaque = (n: number) => oficiais === null || oficiais.has(n);
  const medidas = d.curvas.filter((c) => destaque(c.n)).map((c) => c.n);
  const semZona = duvidosas.filter((n) => d.curvas.some((c) => c.n === n)).map((n) => t.curvaLonga.replace("{n}", String(n)));
  const descricao = (oficiais ? t.descricaoOficial : t.descricao).replace("{volta}", volta).replace("{n}", String(d.curvas.length))
      .replace("{medidas}", medidas.length ? medidas.join(", ") : "—")
    + (zonas.length ? ` ${t.travagem.replace("{volta}", volta)}: ${zonas.map((z) => z.n).join(", ")}.` : "");
  return (
    <Cartao titulo={t.titulo} idTitulo="mapa-titulo">
      <p className="text-texto-2">{(oficiais ? t.textoOficial : t.texto).replace("{volta}", volta)}</p>
      {(real || preparar) && <p className="text-texto-2">{!real ? t.real.emPreparacao : ptsReal ? t.real.sobreposto : t.real.naoAlinha}</p>}
      <svg
        viewBox={`0 0 ${d.largura} ${d.altura}`}
        className="h-auto max-h-[36rem] w-full max-w-2xl rounded-lg border border-linha bg-superficie"
        role="img"
        aria-label={descricao}
      >
        {/* Sem o real, a faixa larga é o próprio traçado do jogo (como antes). */}
        <polygon points={ptsReal ? d.linha(ptsReal) : d.contorno} fill="none" stroke="var(--superficie-2)" strokeWidth={26} strokeLinejoin="round" />
        <polygon points={d.contorno} fill="none" stroke="var(--linha-forte)" strokeWidth={5} strokeLinejoin="round" />
        {zonas.map((z) => (
          <g key={z.n}>
            <title>{t.travagem.replace("{volta}", volta) + " · " + t.curvaLonga.replace("{n}", String(z.n))}</title>
            <polyline points={d.linha(z.pts)} fill="none" stroke="var(--vermelho-dado)" strokeWidth={11} strokeLinecap="round" strokeLinejoin="round" />
          </g>
        ))}
        <g>
          <title>{t.partida}</title>
          <circle cx={d.partida[0]} cy={d.partida[1]} r={13} fill="var(--texto)" stroke="var(--superficie)" strokeWidth={5} />
        </g>
        <NumerosMapa d={d} destaque={destaque} estilo={(n) => {
          const r = numReal.get(n);
          return {
            titulo: r === undefined
              ? t.curvaLonga.replace("{n}", String(n))
              : t.curvaReal.replace("{n}", String(n)).replace("{real}", String(r)),
          };
        }} />
      </svg>
      <ul className="flex flex-wrap gap-x-6 gap-y-1 text-sm text-texto-3">
        <li><span aria-hidden="true">● </span>{t.partida}</li>
        {zonas.length > 0 && (
          <li className="inline-flex items-center gap-2">
            <svg aria-hidden="true" width="24" height="8" viewBox="0 0 24 8"><line x1="4" y1="4" x2="20" y2="4" stroke="var(--vermelho-dado)" strokeWidth={6} strokeLinecap="round" /></svg>
            {t.travagem.replace("{volta}", volta)}
          </li>
        )}
        {oficiais && medidas.length > 0 && (
          <li className="inline-flex items-center gap-2">
            <svg aria-hidden="true" width="18" height="18" viewBox="0 0 18 18"><rect x="1" y="1" width="16" height="16" rx="3" fill="none" stroke="var(--texto-3)" strokeWidth={1.5} /></svg>
            {t.comMedidas}
          </li>
        )}
        {oficiais && medidas.length < d.curvas.length && (
          <li className="inline-flex items-center gap-2">
            <svg aria-hidden="true" width="18" height="18" viewBox="0 0 18 18"><line x1="4" y1="9" x2="16" y2="9" stroke="var(--texto-3)" strokeWidth={1.5} /><circle cx="4" cy="9" r="3" fill="var(--texto-3)" /></svg>
            {t.semMedidas}
          </li>
        )}
      </ul>
      {semZona.length > 0 && <p className="text-sm text-texto-3">{t.travagemDuvidosa.replace("{curvas}", semZona.join(", "))}</p>}
      {(ptsReal || oficiais) && <AtribuicaoOsm t={t.real} curvas={!!oficiais} />}
    </Cartao>
  );
}

/** Ainda sem nenhuma volta com mapa nesta sessão: só o traçado real (sem a meta, que o
 *  OpenStreetMap não marca; curvas só se o OSM as numerar). */
function MapaSoReal({ real, t }: { real: TracadoReal; t: Textos }) {
  const centro: [number, number] = [
    real.lonlat.reduce((s, p) => s + p[0], 0) / real.lonlat.length,
    real.lonlat.reduce((s, p) => s + p[1], 0) / real.lonlat.length,
  ];
  const pts = projetar(real.lonlat, centro);
  const curvas = projetar(real.curvas.map((c): [number, number] => [c[1], c[2]]), centro)
    .map((p, i): [number, number, number] => [real.curvas[i][0], p[0], p[1]]);
  const d = desenho({ pts, curvas });
  return (
    <Cartao titulo={t.titulo} idTitulo="mapa-titulo">
      <p className="text-texto-2">{t.real.semVoltas}</p>
      {d.curvas.length > 0 && <p className="text-texto-2">{t.real.numeracaoOsm}</p>}
      <svg
        viewBox={`0 0 ${d.largura} ${d.altura}`}
        className="h-auto max-h-[36rem] w-full max-w-2xl rounded-lg border border-linha bg-superficie"
        role="img"
        aria-label={t.descricaoReal.replace("{n}", String(d.curvas.length))}
      >
        <polygon points={d.contorno} fill="none" stroke="var(--superficie-2)" strokeWidth={26} strokeLinejoin="round" />
        <polygon points={d.contorno} fill="none" stroke="var(--linha-forte)" strokeWidth={5} strokeLinejoin="round" />
        <NumerosMapa d={d} destaque={() => true} estilo={(n) => ({ titulo: t.curvaLonga.replace("{n}", String(n)) })} />
      </svg>
      <AtribuicaoOsm t={t.real} />
    </Cartao>
  );
}
