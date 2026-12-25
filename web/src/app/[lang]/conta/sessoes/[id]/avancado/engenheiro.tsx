"use client";

import { ArrowRight, TriangleAlert } from "lucide-react";
import { fimDoTroco, janelaDoTroco, type Janela, type Par, type TextosAvancado } from "@/lib/avancado-grafico";
import { deltaMs, type Sep } from "@/lib/tempos";
import { Cartao } from "../../../../_painel/blocos";
import { corDif } from "./palco";

/** "0,15 s" nunca parte a linha entre o número e a unidade. */
const comUnidades = (s: string) => s.replace(/(\d) (?=(?:s|m|km\/h)(?![\p{L}\d]))/gu, "$1\u00a0");

/** O que o engenheiro vê num par de voltas. `semPar`: o que dizer sem comparação. */
export function Engenheiro({ par, semPar, t, aCarregar, sep, mostrar }: {
  par: Par; semPar: string; t: TextosAvancado; aCarregar: boolean; sep: Sep; mostrar: (j: Janela, d: number) => void;
}) {
  return (
    <Cartao titulo={t.engenheiro.titulo} idTitulo="avancado-engenheiro">
      <div aria-live="polite" aria-busy={aCarregar} className={`flex flex-1 flex-col gap-3 ${aCarregar ? "opacity-50" : ""}`}>
        {par.b && par.totalMs !== null && (
          <p className={`font-titulo text-4xl leading-none font-bold tabular-nums ${corDif(par.totalMs)}`}>{deltaMs(par.totalMs, sep)} s</p>
        )}
        {par.resumo && <p className="max-w-prose text-lg">{comUnidades(par.resumo)}</p>}
        {!par.b && <p className="max-w-prose">{semPar}</p>}
        {par.frases.length > 0 && (
          <ol className="flex flex-col border-t border-linha">
            {par.frases.map((f) => (
              <li key={`${f.de}-${f.ate}`} className="border-b border-linha">
                <button type="button" title={t.engenheiro.ver}
                  onClick={() => mostrar(janelaDoTroco({ w0: f.de, w1: f.ate }, par.comprimentoM), fimDoTroco(par.curvas, f.ate))}
                  className="flex min-h-12 w-full cursor-pointer items-center justify-between gap-4 py-2.5 text-left hover:bg-superficie-2">
                  <span>{comUnidades(f.texto)}</span>
                  <ArrowRight aria-hidden size={18} strokeWidth={1.75} className="shrink-0 text-texto-3" />
                </button>
              </li>
            ))}
          </ol>
        )}
        {par.avisos.length > 0 && (
          <ul className="flex flex-col gap-1.5 text-sm text-texto-2">
            {par.avisos.map((a) => (
              <li key={a} className="flex gap-2"><TriangleAlert aria-hidden size={16} strokeWidth={1.75} className="mt-0.5 shrink-0 text-amarelo" />{a}</li>
            ))}
          </ul>
        )}
        {par.b && <p className="mt-auto text-sm text-texto-3">{t.engenheiro.nota}</p>}
      </div>
    </Cartao>
  );
}
