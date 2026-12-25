"use client";

import { useMemo, useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode, type Ref } from "react";
import { ChevronLeft, ChevronRight, ZoomIn, ZoomOut } from "lucide-react";
import {
  curvaEm, curvaVizinha, IGUAL_MS, janela as fazerJanela, janelaDoTroco, marcas, MEIA_JANELA_M, nomeDaCurva, numerosNaPista, valorEm,
  type CurvaAvancada, type Janela, type MapaAvancado, type Serie, type TextosAvancado,
} from "@/lib/avancado-grafico";
import { deltaMs, type Sep } from "@/lib/tempos";
import { type Cursor, useCursor } from "./cursor";
import { MapaCursor } from "./mapa-cursor";

// O que todos os gráficos por distância têm em comum (os das duas voltas e os do carro): o mesmo cursor
// e a mesma janela, o rato, o dedo, o teclado, a barra com as curvas e o eixo dos metros.

type T = TextosAvancado["graficos"];
export type Metros = (d: number, unidade?: boolean) => string;

export const pct = (d: number, j: Janela) => ((d - j.de) / (j.ate - j.de)) * 100;
export const topo = (v: number, c: { min: number; max: number }) => (1 - (v - c.min) / (c.max - c.min)) * 100;
/** Vermelho = atrás, verde = à frente. Só em números de 24 px ou mais (contraste, BRAND-BOOK
 *  §4.4); nos pequenos a cor vai numa marca ao lado e o número fica na cor do texto. */
export const corDif = (ms: number) => (Math.abs(ms) < IGUAL_MS ? "text-texto-2" : ms > 0 ? "text-vermelho-dado" : "text-verde");
export const fundoDif = (ms: number) => (Math.abs(ms) < IGUAL_MS ? "bg-linha-forte" : ms > 0 ? "bg-vermelho-dado" : "bg-verde");
export const Marca = ({ ms }: { ms: number }) => <span aria-hidden className={`inline-block size-2.5 shrink-0 ${fundoDif(ms)}`} />;

/** O rato, o dedo e o teclado sobre um conjunto de gráficos. `area`: a que mede a largura; com vários
 *  gráficos lado a lado, cada um traz `data-area` e vale o que se está a tocar. */
export function usePalco({ passo, comprimentoM, curvas, cursor, janela, mudarJanela }: {
  passo: number; comprimentoM: number; curvas: CurvaAvancada[]; cursor: Cursor; janela: Janela | null; mudarJanela: (j: Janela | null) => void;
}) {
  const j = useMemo<Janela>(() => janela ?? { de: 0, ate: comprimentoM }, [janela, comprimentoM]);
  // Rato: arrastar escolhe um troço para ampliar. Dedo: anda com o cursor (para cima e para baixo
  // é a página que anda).
  const area = useRef<HTMLDivElement>(null);
  const inicio = useRef<number | null>(null);
  const antes = useRef(0);
  const tocada = useRef<Element | null>(null);
  const [selecao, setSelecao] = useState<Janela | null>(null);
  const metroEm = (e: PointerEvent) => {
    // Com o rato carregado, os eventos vêm todos do conjunto: vale o gráfico onde se carregou.
    if (inicio.current === null) tocada.current = (e.target as Element).closest?.("[data-area]") ?? null;
    const r = (tocada.current ?? area.current)?.getBoundingClientRect();
    if (!r?.width) return null;
    const k = Math.min(Math.max((e.clientX - r.left) / r.width, 0), 1);
    return j.de + k * (j.ate - j.de);
  };
  const mover = (d: number) => cursor.mudar(Math.round(Math.min(Math.max(d, 0), comprimentoM)));
  function aoMexer(e: PointerEvent<HTMLDivElement>) {
    const d = metroEm(e);
    if (d === null) return;
    mover(d);
    if (inicio.current !== null && Math.abs(d - inicio.current) * 200 > j.ate - j.de) {
      setSelecao({ de: Math.min(d, inicio.current), ate: Math.max(d, inicio.current) });
    }
  }
  function aoCarregar(e: PointerEvent<HTMLDivElement>) {
    if (e.button !== 0) return;
    const d = metroEm(e);
    if (d === null) return;
    antes.current = cursor.ler();
    mover(d);
    if (e.pointerType === "mouse") {
      inicio.current = d;
      e.currentTarget.setPointerCapture(e.pointerId);
    }
  }
  function aoLargar() {
    if (selecao && selecao.ate - selecao.de >= 40) mudarJanela(fazerJanela(selecao.de, selecao.ate, comprimentoM));
    inicio.current = null;
    setSelecao(null);
  }

  /** O dedo afinal estava a andar com a página: o cursor volta para onde estava. */
  function aoCancelar() {
    mover(antes.current);
    inicio.current = null;
    setSelecao(null);
  }

  /** Mexe o cursor e, se sair da janela ampliada, leva-a atrás. */
  function irPara(d: number) {
    const alvo = Math.min(Math.max(d, 0), comprimentoM);
    mover(alvo);
    if (janela && (alvo < janela.de || alvo > janela.ate)) {
      const meia = (janela.ate - janela.de) / 2;
      mudarJanela(fazerJanela(alvo - meia, alvo + meia, comprimentoM));
    }
  }
  function irACurva(c: CurvaAvancada | null) {
    if (!c) return;
    mover(c.apice);
    if (janela) mudarJanela(janelaDoTroco(c, comprimentoM));
  }
  function ampliar() {
    if (janela) return mudarJanela(null);
    const d = cursor.ler();
    const c = curvaEm(curvas, d);
    mudarJanela(c ? janelaDoTroco(c, comprimentoM) : fazerJanela(d - MEIA_JANELA_M, d + MEIA_JANELA_M, comprimentoM));
  }
  function aoTeclar(e: KeyboardEvent) {
    const d = cursor.ler();
    const salto = e.shiftKey ? 50 : passo;
    const accoes: Record<string, () => void> = {
      ArrowRight: () => irPara(d + salto), ArrowUp: () => irPara(d + salto),
      ArrowLeft: () => irPara(d - salto), ArrowDown: () => irPara(d - salto),
      PageDown: () => irACurva(curvaVizinha(curvas, d, 1)), PageUp: () => irACurva(curvaVizinha(curvas, d, -1)),
      Home: () => irPara(j.de), End: () => irPara(j.ate),
      Enter: ampliar, Escape: () => mudarJanela(null),
    };
    const f = accoes[e.key];
    if (!f || e.ctrlKey || e.metaKey || e.altKey) return;
    e.preventDefault();
    f();
  }

  return {
    j, area, selecao, mover, irACurva, ampliar,
    eventos: { onKeyDown: aoTeclar, onPointerDown: aoCarregar, onPointerMove: aoMexer, onPointerUp: aoLargar, onPointerCancel: aoCancelar },
  };
}
export type Palco_ = ReturnType<typeof usePalco>;

/** Onde está o cursor, o mapa pequeno (no telemóvel) e os botões das curvas; fica colada ao topo. */
export function Barra({ p, mapa, comprimentoM, curvas, janela, cursor, dif, passo, t, sep, metros }: {
  p: Palco_; mapa: MapaAvancado | null; comprimentoM: number; curvas: CurvaAvancada[]; janela: Janela | null; cursor: Cursor;
  dif: Serie | null; passo: number; t: T; sep: Sep; metros: Metros;
}) {
  const botao = "inline-flex min-h-11 min-w-11 cursor-pointer items-center justify-center gap-2 rounded-lg border border-linha-forte px-3 text-sm whitespace-nowrap hover:bg-superficie-2";
  return (
    <div className="sticky top-0 z-10 -mx-4 flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-linha bg-superficie px-4 py-2 sm:-mx-5 sm:px-5 @4xl:mx-0 @4xl:px-0">
      {mapa && (
        <div className="@4xl:hidden">
          <MapaCursor pequeno mapa={mapa} comprimentoM={comprimentoM} curvas={curvas} janela={janela} cursor={cursor} rotulo={t.mapa} />
        </div>
      )}
      <div className="min-w-0 flex-1">
        <Onde cursor={cursor} curvas={curvas} dif={dif} passo={passo} t={t} sep={sep} metros={metros} ampliado={!!janela} />
      </div>
      <div className="flex w-full gap-2 @2xl:w-auto">
        <button type="button" className={botao} aria-label={t.anterior} title={t.anterior} onClick={() => p.irACurva(curvaVizinha(curvas, cursor.ler(), -1))} disabled={!curvas.length}>
          <ChevronLeft aria-hidden size={18} strokeWidth={1.75} />
        </button>
        <button type="button" className={`${botao} flex-1 @2xl:min-w-36 @2xl:flex-none`} onClick={p.ampliar}>
          {janela ? <ZoomOut aria-hidden size={18} strokeWidth={1.75} /> : <ZoomIn aria-hidden size={18} strokeWidth={1.75} />}
          {janela ? t.voltaToda : t.ampliar}
        </button>
        <button type="button" className={botao} aria-label={t.seguinte} title={t.seguinte} onClick={() => p.irACurva(curvaVizinha(curvas, cursor.ler(), 1))} disabled={!curvas.length}>
          <ChevronRight aria-hidden size={18} strokeWidth={1.75} />
        </button>
      </div>
    </div>
  );
}

export const onde = (curvas: CurvaAvancada[], d: number, t: T) => {
  const c = curvaEm(curvas, d);
  return c ? t.curva.replace("{n}", nomeDaCurva(c)) : t.reta;
};
export const palavra = (ms: number, t: T) => (Math.abs(ms) < 1 ? t.igual : ms > 0 ? t.atras : t.frente);

/** Onde está o cursor e quanto vai de diferença. Sempre duas linhas de uma linha só: ao andar com
 *  o cursor os gráficos por baixo não saltam. */
export function Onde({ cursor, curvas, dif, passo, t, sep, metros, ampliado }: {
  cursor: Cursor; curvas: CurvaAvancada[]; dif: Serie | null; passo: number; t: T; sep: Sep; metros: Metros; ampliado: boolean;
}) {
  const d = useCursor(cursor);
  const ms = dif && valorEm(dif, passo, d);
  return (
    <p className="font-titulo text-xl leading-6 font-bold">
      <span className="block truncate">
        {onde(curvas, d, t)} <span className="text-base font-normal text-texto-2 tabular-nums">{metros(d)}</span>
      </span>
      {dif && (
        <span className="flex items-center gap-2 whitespace-nowrap">
          {ms === null ? "—" : (
            <>
              <Marca ms={ms} />
              <span className="tabular-nums">{deltaMs(ms, sep)} s</span>
              <span className="truncate font-sans text-sm font-normal text-texto-2">{ampliado ? t.desdeAqui : palavra(ms, t)}</span>
            </>
          )}
        </span>
      )}
    </p>
  );
}

/** Um conjunto de gráficos: um só controlo para o teclado e para leitores de ecrã, que ouvem o que
 *  `texto` disser do metro onde está o cursor. */
export function Deslizador({ cursor, comprimentoM, rotulo, texto, descricao, className = "flex flex-col gap-1.5", children, ...eventos }: {
  cursor: Cursor; comprimentoM: number; rotulo: string; texto: (d: number) => string; descricao: string; className?: string;
  children: ReactNode;
} & Palco_["eventos"]) {
  const d = useCursor(cursor);
  return (
    <div tabIndex={0} role="slider" aria-label={rotulo} aria-valuemin={0} aria-valuemax={comprimentoM} aria-valuenow={d}
      aria-valuetext={texto(d)} aria-describedby={descricao}
      className={`scroll-mt-28 cursor-crosshair touch-pan-y select-none ${className}`} {...eventos}>
      {children}
    </div>
  );
}

/** O troço que se está a escolher com o rato, para ampliar. */
export function Selecao({ p }: { p: Palco_ }) {
  return p.selecao && (
    <span aria-hidden className="absolute inset-y-0 border-x border-texto bg-texto/10"
      style={{ left: `${pct(p.selecao.de, p.j)}%`, right: `${100 - pct(p.selecao.ate, p.j)}%` }} />
  );
}

export function LinhaCursor({ cursor, j }: { cursor: Cursor; j: Janela }) {
  const x = pct(useCursor(cursor), j);
  return x < 0 || x > 100 ? null : <span aria-hidden className="absolute inset-y-0 w-px bg-texto" style={{ left: `${x}%` }} />;
}

/** Os números das curvas por cima dos gráficos, em duas linhas para não se atropelarem: as
 *  medidas primeiro, e das que só o mapa tem as que ainda couberem. */
export function NumerosCurvas({ curvas, j, area: ref }: { curvas: CurvaAvancada[]; j: Janela; area: Ref<HTMLDivElement> }) {
  const filas: number[][] = [[], []];
  const lugares = numerosNaPista(curvas).flatMap(({ n, em, forte }) => {
    const x = pct(em, j);
    if (x < 0 || x > 100) return [];
    const fila = filas.findIndex((f) => f.every((y) => Math.abs(y - x) >= 4.5));
    if (fila < 0) return [];
    filas[fila].push(x);
    return [{ n, x, fila, forte }];
  });
  return (
    <div ref={ref} aria-hidden className={`relative ml-9 ${lugares.some((l) => l.fila) ? "h-8" : "h-4"}`}>
      {lugares.map(({ n, x, fila, forte }) => (
        <span key={n} className={`absolute -translate-x-1/2 font-titulo text-sm leading-4 ${forte ? "font-semibold text-texto-2" : "text-texto-3"} ${fila ? "top-0" : "bottom-0"}`} style={{ left: `${x}%` }}>{n}</span>
      ))}
    </div>
  );
}

/** Os metros, por baixo do último gráfico. `maximo`: quantas marcas cabem. */
export function EixoMetros({ j, metros, meta, maximo }: { j: Janela; metros: Metros; meta: string; maximo?: number }) {
  return (
    <>
      <div aria-hidden className="relative ml-9 h-5 text-xs text-texto-3 tabular-nums">
        {marcas(j, maximo).map((d) => {
          const x = pct(d, j);
          return <span key={d} className={`absolute top-1 whitespace-nowrap ${x < 4 ? "" : x > 96 ? "-translate-x-full" : "-translate-x-1/2"}`} style={{ left: `${x}%` }}>{metros(d, false)}</span>;
        })}
      </div>
      <p aria-hidden className="ml-9 text-xs text-texto-3">{meta}</p>
    </>
  );
}
