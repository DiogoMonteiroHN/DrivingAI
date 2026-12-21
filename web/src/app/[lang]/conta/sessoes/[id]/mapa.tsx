import { desenho, type Mapa } from "@/lib/mapa";
import { alinhar, numeracaoReal, projetar, realNoJogo, zonasTravagem, type TracadoReal } from "@/lib/pista-real";
import { Cartao } from "../../../_painel/blocos";

type Textos = {
  titulo: string; texto: string; partida: string; curvaLonga: string; descricao: string;
  travagem: string; curvaReal: string; descricaoReal: string;
  real: { sobreposto: string; naoAlinha: string; emPreparacao: string; semVoltas: string; numeracaoOsm: string; contribuidores: string; dados: string };
};

const OSM_COPYRIGHT = "https://www.openstreetmap.org/copyright";
/** Os traçados derivados, públicos (ver docs/legal/marcas-e-licencas.md): o mesmo ficheiro que o site usa. */
const DADOS = "/dados/pistas-osm.json";

/** Atribuição do OpenStreetMap, visível sempre que o traçado real aparece (ver docs/legal/marcas-e-licencas.md). */
function Atribuicao({ t }: { t: Textos["real"] }) {
  return (
    <p className="text-sm text-texto-3">
      © <a href={OSM_COPYRIGHT} className="underline" target="_blank" rel="noopener noreferrer">{t.contribuidores}</a>
      {" · "}
      <a href={DADOS} className="underline">{t.dados}</a>
    </p>
  );
}

/** Mapa da pista com as curvas numeradas (a mesma numeração da tabela curva a curva), as
 *  zonas de travagem da volta e, quando há, o traçado real do OpenStreetMap por baixo. */
export function MapaPista({ escolhido, real, preparar, travagens, t }: {
  escolhido: { mapa: Mapa; volta: number } | null;
  real: TracadoReal | null;
  /** A pista está na lista do script (só então se diz "em preparação"). */
  preparar: boolean;
  travagens: { curva: number; travagem_m?: number | null }[];
  t: Textos;
}) {
  if (!escolhido) return real ? <MapaSoReal real={real} t={t} /> : null;
  const mapa = escolhido.mapa;
  const al = real ? alinhar(mapa.pts, projetar(real.lonlat)) : null;
  const ptsReal = real && al ? realNoJogo(real, al) : null;
  const numReal = real && al ? numeracaoReal(mapa, real, al) : new Map<number, number>();
  const zonas = zonasTravagem(mapa, travagens);
  const d = desenho(mapa, 1000, 60, ptsReal ? [ptsReal] : []);
  const volta = String(escolhido.volta);
  const descricao = t.descricao.replace("{volta}", volta).replace("{n}", String(d.curvas.length))
    + (zonas.length ? ` ${t.travagem.replace("{volta}", volta)}: ${zonas.map((z) => z.n).join(", ")}.` : "");
  return (
    <Cartao titulo={t.titulo} idTitulo="mapa-titulo">
      <p className="text-texto-2">{t.texto.replace("{volta}", volta)}</p>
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
        {d.curvas.map((c) => {
          const r = numReal.get(c.n);
          const titulo = r === undefined
            ? t.curvaLonga.replace("{n}", String(c.n))
            : t.curvaReal.replace("{n}", String(c.n)).replace("{real}", String(r));
          return (
            <g key={c.n}>
              <title>{titulo}</title>
              <rect x={c.xy[0] - 22} y={c.xy[1] - 22} width={44} height={44} rx={6} fill="var(--superficie)" stroke="var(--texto-3)" strokeWidth={2} />
              <text x={c.xy[0]} y={c.xy[1]} textAnchor="middle" dominantBaseline="central" fontSize={26} fontWeight={600} fill="var(--texto)">
                {c.n}
              </text>
            </g>
          );
        })}
      </svg>
      <ul className="flex flex-wrap gap-x-6 gap-y-1 text-sm text-texto-3">
        <li><span aria-hidden="true">● </span>{t.partida}</li>
        {zonas.length > 0 && (
          <li className="inline-flex items-center gap-2">
            <svg aria-hidden="true" width="24" height="8" viewBox="0 0 24 8"><line x1="4" y1="4" x2="20" y2="4" stroke="var(--vermelho-dado)" strokeWidth={6} strokeLinecap="round" /></svg>
            {t.travagem.replace("{volta}", volta)}
          </li>
        )}
      </ul>
      {ptsReal && <Atribuicao t={t.real} />}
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
        {d.curvas.map((c) => (
          <g key={c.n}>
            <title>{t.curvaLonga.replace("{n}", String(c.n))}</title>
            <rect x={c.xy[0] - 22} y={c.xy[1] - 22} width={44} height={44} rx={6} fill="var(--superficie)" stroke="var(--texto-3)" strokeWidth={2} />
            <text x={c.xy[0]} y={c.xy[1]} textAnchor="middle" dominantBaseline="central" fontSize={26} fontWeight={600} fill="var(--texto)">
              {c.n}
            </text>
          </g>
        ))}
      </svg>
      <Atribuicao t={t.real} />
    </Cartao>
  );
}
