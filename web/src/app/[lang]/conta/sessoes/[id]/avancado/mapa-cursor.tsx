"use client";

import { useMemo } from "react";
import { type CurvaAvancada, IGUAL_MS, type Janela, type MapaAvancado, noMapa, numerosNaPista, trocoNoMapa } from "@/lib/avancado-grafico";
import { colocarNumeros, type TamanhoNumeros } from "@/lib/mapa";
import { type Cursor, useCursor } from "./cursor";

const linha = (pts: [number, number][]) => pts.map(([x, y]) => `${Math.round(x)},${Math.round(y)}`).join(" ");

/** A pista com o ponto onde está o cursor, o troço ampliado e as curvas onde se ganha (verde) ou
 *  perde (vermelho) tempo. `pequeno`: no telemóvel, por cima dos gráficos, sem números. */
export function MapaCursor({ mapa, comprimentoM, curvas, janela, cursor, rotulo, pequeno = false }: {
  mapa: MapaAvancado; comprimentoM: number; curvas: CurvaAvancada[]; janela: Janela | null; cursor: Cursor; rotulo: string; pequeno?: boolean;
}) {
  const grosso = pequeno ? 3 : 1;
  return (
    <svg viewBox={`0 0 ${mapa.largura} ${mapa.altura}`} role="img" aria-label={rotulo}
      className={pequeno ? "h-14 w-auto max-w-20 shrink-0" : "h-auto max-h-72 w-full"}>
      <polygon points={linha(mapa.pts)} fill="none" stroke="var(--linha-forte)" strokeWidth={6 * grosso} strokeLinejoin="round" />
      {!pequeno && curvas.map((c) => c.difMs !== null && Math.abs(c.difMs) >= IGUAL_MS && (
        <polyline key={c.curva} points={linha(trocoNoMapa(mapa, { de: c.w0, ate: c.w1 }, comprimentoM))} fill="none"
          stroke={c.difMs > 0 ? "var(--vermelho-dado)" : "var(--verde)"} strokeWidth={13} strokeLinecap="round" strokeLinejoin="round" />
      ))}
      {janela && (
        <polyline points={linha(trocoNoMapa(mapa, janela, comprimentoM))} fill="none" stroke="var(--texto)"
          strokeWidth={pequeno ? 26 : 34} strokeOpacity={pequeno ? 1 : 0.22} strokeLinecap="round" strokeLinejoin="round" />
      )}
      {!pequeno && <Meta mapa={mapa} comprimentoM={comprimentoM} />}
      {!pequeno && <Numeros mapa={mapa} curvas={curvas} comprimentoM={comprimentoM} />}
      <Ponto mapa={mapa} comprimentoM={comprimentoM} cursor={cursor} raio={pequeno ? 52 : 22} />
    </svg>
  );
}

/** O mapa ocupa uns 300 px: números maiores do que no da página simples. Nenhum fica em cima da
 *  pista, onde estão as cores e o cursor. */
const TAMANHO: TamanhoNumeros = { caixa: 56, letra: 42, outra: 56, letraOutra: 36 };

/** Os números das curvas ao lado da pista, sem se taparem; as que só o mapa tem, mais discretas. */
function Numeros({ mapa, curvas, comprimentoM }: { mapa: MapaAvancado; curvas: CurvaAvancada[]; comprimentoM: number }) {
  const numeros = useMemo(() => {
    const daPista = numerosNaPista(curvas);
    const d = { largura: mapa.largura, altura: mapa.altura, pontos: mapa.pts, curvas: daPista.map((c) => ({ n: c.n, xy: noMapa(mapa, c.em, comprimentoM) })) };
    return colocarNumeros(d, () => false, TAMANHO).map((c) => ({ ...c, forte: !!daPista.find((x) => x.n === c.n)?.forte }));
  }, [mapa, curvas, comprimentoM]);
  return numeros.map(({ n, xy, em, forte }) => (
    <g key={n}>
      <line x1={xy[0]} y1={xy[1]} x2={em[0]} y2={em[1]} stroke="var(--texto-3)" strokeWidth={3} />
      <text x={em[0]} y={em[1]} textAnchor="middle" dominantBaseline="central" fontSize={forte ? TAMANHO.letra : TAMANHO.letraOutra}
        fontWeight={forte ? 600 : 400} fill={forte ? "var(--texto-2)" : "var(--texto-3)"} stroke="var(--superficie)" strokeWidth={12} paintOrder="stroke" className="font-titulo">
        {n}
      </text>
    </g>
  ));
}

/** A meta: um risco atravessado na pista. */
function Meta({ mapa, comprimentoM }: { mapa: MapaAvancado; comprimentoM: number }) {
  const [a, b] = [noMapa(mapa, 0, comprimentoM), noMapa(mapa, Math.min(30, comprimentoM), comprimentoM)];
  const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
  const [nx, ny] = [(-(b[1] - a[1]) / l) * 22, ((b[0] - a[0]) / l) * 22];
  return <line x1={a[0] - nx} y1={a[1] - ny} x2={a[0] + nx} y2={a[1] + ny} stroke="var(--texto)" strokeWidth={7} />;
}

function Ponto({ mapa, comprimentoM, cursor, raio }: { mapa: MapaAvancado; comprimentoM: number; cursor: Cursor; raio: number }) {
  const [x, y] = noMapa(mapa, useCursor(cursor), comprimentoM);
  return <circle cx={x} cy={y} r={raio} fill="var(--texto)" stroke="var(--superficie)" strokeWidth={raio / 3} />;
}
