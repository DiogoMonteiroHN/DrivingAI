"use client";

import { useMemo, type ReactNode } from "react";
import { indiceEm, linha, type CurvaAvancada, type Janela, type MapaAvancado, type Serie, type TextosAvancado } from "@/lib/avancado-grafico";
import type { Sep } from "@/lib/tempos";
import { type Cursor, useCursor } from "./cursor";
import { Barra, Deslizador, EixoMetros, LinhaCursor, type Metros, NumerosCurvas, onde, type Palco_, pct, Selecao, topo, usePalco } from "./palco";

// Gráficos do carro, uma volta só: vários canais por distância com o mesmo cursor e a mesma janela dos
// das duas voltas. Cada canal traz o seu passo (os extras vêm de 5 em 5 m ou de 20 em 20 m).

export type CanalCarro = {
  id: string; nome: string; unidade?: string;
  s: Serie; passo: number;
  altura: string; min: number; max: number; grelha: number[];
  /** Como se escreve um valor. */
  f: (v: number) => string;
  degraus?: boolean;
  /** Pontos marcados em cima do traço: cheios ou só a linha. */
  pontos?: { em: number; v: number; cheio: boolean }[];
  /** Troços realçados (metros). */
  faixas?: [number, number][];
  /** O que os pontos e as faixas querem dizer. */
  legenda?: ReactNode;
};
/** Um estado (ligado ou desligado) ao longo da volta. */
export type FaixaCarro = { id: string; nome: string; s: Serie; passo: number; trocos: [number, number][] };

export const noMetro = (c: { s: Serie; passo: number }, d: number) => c.s[indiceEm(d, c.passo, c.s.length)];
/** O valor no cursor, com a unidade. */
export function Valor({ c, cursor }: { c: Pick<CanalCarro, "s" | "passo" | "f" | "unidade">; cursor: Cursor }) {
  const v = noMetro(c, useCursor(cursor));
  return <>{v === null ? "—" : `${c.f(v)}${c.unidade ? ` ${c.unidade}` : ""}`}</>;
}

const TRACO = { fill: "none", vectorEffect: "non-scaling-stroke", strokeLinejoin: "round" } as const;
/** Um canal: a grelha, o traço, o que se marca nele e o cursor. */
export function Grafico({ c, p, cursor, curvas }: { c: CanalCarro; p: Palco_; cursor: Cursor; curvas: CurvaAvancada[] }) {
  const { j } = p;
  const d = useMemo(() => linha(c.s, c.passo, c.min, c.max, j, c.degraus), [c, j]);
  return (
    <div data-area className={`relative ml-9 border-y border-linha ${c.altura}`}>
      {c.grelha.map((g) => (
        <span key={g} aria-hidden className="absolute right-full mr-1.5 -translate-y-1/2 text-xs leading-none whitespace-nowrap text-texto-3 tabular-nums"
          style={{ top: `${topo(g, c)}%` }}>{c.f(g)}</span>
      ))}
      <svg aria-hidden viewBox={`${j.de} 0 ${j.ate - j.de} 100`} preserveAspectRatio="none" className="absolute inset-0 h-full w-full overflow-hidden">
        {curvas.map((k) => <rect key={k.curva} x={k.w0} width={k.w1 - k.w0} y={0} height={100} fill="var(--superficie-2)" />)}
        {c.faixas?.map(([a, b]) => <rect key={a} x={a} width={b - a} y={0} height={100} fill="var(--amarelo)" fillOpacity={0.4} />)}
        {c.grelha.map((g) => <line key={g} x1={j.de} x2={j.ate} y1={topo(g, c)} y2={topo(g, c)} stroke={g === 0 ? "var(--linha-forte)" : "var(--linha)"} {...TRACO} />)}
        <path d={d} stroke="var(--texto)" strokeWidth={2} {...TRACO} />
      </svg>
      {c.pontos?.map((x) => x.em >= j.de && x.em <= j.ate && (
        <span key={x.em} aria-hidden className={`absolute size-2 -translate-1/2 rounded-full ${x.cheio ? "bg-texto ring-2 ring-superficie" : "border-2 border-texto bg-superficie"}`}
          style={{ left: `${pct(x.em, j)}%`, top: `${topo(x.v, c)}%` }} />
      ))}
      <Selecao p={p} />
      <LinhaCursor cursor={cursor} j={j} />
    </div>
  );
}

/** Um estado: cheio onde esteve ligado. */
function Estado({ e, j, cursor, t }: { e: FaixaCarro; j: Janela; cursor: Cursor; t: { ligado: string; desligado: string } }) {
  const v = noMetro(e, useCursor(cursor));
  return (
    <div>
      <div aria-hidden className="ml-9 flex items-baseline justify-between gap-2 text-sm leading-5">
        <span className="truncate text-texto-2">{e.nome}</span>
        <span className="font-titulo text-base font-semibold">{v === null ? "—" : v === 1 ? t.ligado : t.desligado}</span>
      </div>
      <div data-area className="relative ml-9 h-3 overflow-hidden bg-superficie-2">
        {e.trocos.map(([a, b]) => b > j.de && a < j.ate && (
          <span key={a} aria-hidden className="absolute inset-y-0 bg-texto-2"
            style={{ left: `${pct(Math.max(a, j.de), j)}%`, right: `${100 - pct(Math.min(b, j.ate), j)}%` }} />
        ))}
        <LinhaCursor cursor={cursor} j={j} />
      </div>
    </div>
  );
}

export type Pista = {
  curvas: CurvaAvancada[]; mapa: MapaAvancado | null; comprimentoM: number;
  cursor: Cursor; janela: Janela | null; mudarJanela: (j: Janela | null) => void;
  t: TextosAvancado["graficos"]; sep: Sep; metros: Metros;
};

/** Os canais uns por baixo dos outros. `rotulo`: o que se ouve ao chegar lá com o teclado. */
export function Conjunto({ canais, estados = [], pista, rotulo, nomes }: {
  canais: CanalCarro[]; estados?: FaixaCarro[]; pista: Pista; rotulo: string; nomes: { ligado: string; desligado: string };
}) {
  const { curvas, mapa, comprimentoM, cursor, janela, mudarJanela, t, sep, metros } = pista;
  const p = usePalco({ passo: 5, comprimentoM, curvas, cursor, janela, mudarJanela });
  const texto = (d: number) => [
    `${onde(curvas, d, t)}, ${metros(d)}`,
    ...canais.map((c) => {
      const v = noMetro(c, d);
      return `${c.nome} ${v === null ? "—" : `${c.f(v)} ${c.unidade ?? ""}`.trim()}`;
    }),
    ...estados.map((e) => {
      const v = noMetro(e, d);
      return `${e.nome}: ${v === null ? "—" : v === 1 ? nomes.ligado : nomes.desligado}`;
    }),
  ].join("; ");
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <Barra p={p} mapa={mapa} comprimentoM={comprimentoM} curvas={curvas} janela={janela} cursor={cursor} dif={null} passo={5} t={t} sep={sep} metros={metros} />
      <Deslizador cursor={cursor} comprimentoM={comprimentoM} rotulo={rotulo} texto={texto} descricao="avancado-teclado" {...p.eventos}>
        <NumerosCurvas curvas={curvas} j={p.j} area={p.area} />
        {canais.map((c) => (
          <div key={c.id}>
            <div aria-hidden className="ml-9 flex items-baseline justify-between gap-2 text-sm leading-5">
              <span className="truncate text-texto-2">{c.nome}</span>
              <span className="font-titulo text-base font-semibold whitespace-nowrap tabular-nums"><Valor c={c} cursor={cursor} /></span>
            </div>
            <Grafico c={c} p={p} cursor={cursor} curvas={curvas} />
            {c.legenda && <div className="mt-1 ml-9 flex flex-wrap gap-x-4 gap-y-1 text-xs text-texto-2">{c.legenda}</div>}
          </div>
        ))}
        {estados.map((e) => <Estado key={e.id} e={e} j={p.j} cursor={cursor} t={nomes} />)}
        <EixoMetros j={p.j} metros={metros} meta={t.meta} />
      </Deslizador>
    </div>
  );
}
