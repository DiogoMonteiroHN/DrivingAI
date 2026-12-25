"use client";

import type { Ref, RefObject } from "react";
import { janelaDoTroco, type Arranque, type Janela, type MapaAvancado, type Par, type TextosAvancado } from "@/lib/avancado-grafico";
import type { Sep } from "@/lib/tempos";
import { AtribuicaoOsm } from "../../../../_painel/atribuicao-osm";
import { Cartao } from "../../../../_painel/blocos";
import type { Cursor } from "./cursor";
import { Graficos } from "./graficos";
import { MapaCursor } from "./mapa-cursor";
import type { Metros } from "./palco";
import { CurvasDetalhe, Legenda, NumerosVoltas } from "./tabelas";

/** Mostra um troço nos gráficos de `sitio` e leva lá quem carregou. */
export function mostrarTroco(sitio: RefObject<HTMLDivElement | null>, cursor: Cursor, mudarJanela: (j: Janela | null) => void, j: Janela, d: number) {
  mudarJanela(j);
  cursor.mudar(d);
  const calma = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  sitio.current?.scrollIntoView({ block: "start", behavior: calma ? "auto" : "smooth" });
  sitio.current?.querySelector<HTMLElement>("[role=slider]")?.focus({ preventScroll: true });
}

/** As duas voltas metro a metro: os gráficos com o mapa e os números, e a tabela curva a curva. Serve
 *  para as voltas do piloto e para o traçado de um rival (`igualM` e `nota`: ver `CurvasDetalhe`). */
export function DuasVoltas({ par, mapa, cursor, janela, mudarJanela, t, sep, metros, aCarregar, osm, sitio, igualM, nota }: {
  par: Par; mapa: MapaAvancado | null; cursor: Cursor; janela: Janela | null; mudarJanela: (j: Janela | null) => void;
  t: TextosAvancado; sep: Sep; metros: Metros; aCarregar: boolean; osm: Arranque["osm"]; sitio: RefObject<HTMLDivElement | null>; igualM?: number; nota?: string;
}) {
  return (
    <div ref={sitio as Ref<HTMLDivElement>} aria-busy={aCarregar} className={`flex scroll-mt-4 flex-col gap-5 ${aCarregar ? "opacity-50" : ""}`}>
      <Cartao titulo={t.graficos.titulo} idTitulo="avancado-graficos">
        <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
          <p className="text-sm text-texto-3">{t.graficos.texto}{!par.canaisA.vo && ` ${t.graficos.semVolante}`}</p>
          <Legenda par={par} />
        </div>
        <div className="grid grid-cols-1 gap-6 @4xl:grid-cols-[minmax(0,1fr)_19rem]">
          <Graficos par={par} mapa={mapa} cursor={cursor} janela={janela} mudarJanela={mudarJanela} t={t.graficos} sep={sep} metros={metros} />
          <aside className="flex flex-col gap-5 @4xl:sticky @4xl:top-4 @4xl:self-start">
            {mapa && (
              <div className="hidden @4xl:block">
                <MapaCursor mapa={mapa} comprimentoM={par.comprimentoM} curvas={par.curvas} janela={janela} cursor={cursor} rotulo={t.graficos.mapa} />
              </div>
            )}
            <section aria-labelledby="avancado-numeros" className="flex flex-col gap-2">
              <h3 id="avancado-numeros" className="font-titulo text-xl font-bold">{t.numeros.titulo}</h3>
              <NumerosVoltas par={par} t={t.numeros} sep={sep} />
            </section>
          </aside>
        </div>
        <p id="avancado-teclado" className="hidden text-sm text-texto-3 @4xl:block">{t.graficos.teclado}</p>
        {osm && <AtribuicaoOsm t={osm} curvas />}
      </Cartao>
      <Cartao titulo={t.curvas.titulo} idTitulo="avancado-curvas">
        <CurvasDetalhe par={par} oficiais={!!osm} t={t.curvas} sep={sep} igualM={igualM} nota={nota}
          ver={(c) => mostrarTroco(sitio, cursor, mudarJanela, janelaDoTroco(c, par.comprimentoM), c.apice)} />
      </Cartao>
    </div>
  );
}
