"use client";

import { type CurvaAvancada, IGUAL_MS, type Janela, type MapaAvancado, noMapa, trocoNoMapa } from "@/lib/avancado-grafico";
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
      {!pequeno && numeros(mapa, curvas, comprimentoM).map(({ n, x, y }) => (
        <text key={n} x={x} y={y} textAnchor="middle" dominantBaseline="central" fontSize={40} fontWeight={600} fill="var(--texto-2)"
          stroke="var(--superficie)" strokeWidth={10} paintOrder="stroke" className="font-titulo">
          {n}
        </text>
      ))}
      <Ponto mapa={mapa} comprimentoM={comprimentoM} cursor={cursor} raio={pequeno ? 52 : 22} />
    </svg>
  );
}

/** Onde pôr os números das curvas: do lado de fora da pista (a partir do meio do desenho), mais
 *  longe quando ficavam em cima de outro. */
function numeros(mapa: MapaAvancado, curvas: CurvaAvancada[], comprimentoM: number) {
  const [cx, cy] = mapa.pts.reduce(([x, y], p) => [x + p[0] / mapa.pts.length, y + p[1] / mapa.pts.length], [0, 0]);
  const postos: { n: number; x: number; y: number }[] = [];
  for (const c of curvas) {
    const [x, y] = noMapa(mapa, c.apice, comprimentoM);
    const r = Math.hypot(x - cx, y - cy) || 1;
    const em = (longe: number) => ({
      n: c.curva,
      x: Math.min(Math.max(x + ((x - cx) / r) * longe, 24), mapa.largura - 24),
      y: Math.min(Math.max(y + ((y - cy) / r) * longe, 24), mapa.altura - 24),
    });
    const livre = [46, -46, 90, -90].map(em).find((p) => postos.every((q) => Math.hypot(p.x - q.x, p.y - q.y) > 48));
    postos.push(livre ?? em(46));
  }
  return postos;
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
