"use client";

import { useEffect, useId, useRef, useState, type ComponentType, type KeyboardEvent, type ReactNode } from "react";
import type { Locale } from "@/i18n/config";
import type { Arranque, Janela, MapaAvancado, Par, TextosAvancado } from "@/lib/avancado-grafico";
import type { RespostaExtras } from "@/lib/extras-ecra";
import type { Sep } from "@/lib/tempos";
import { Cartao } from "../../../../_painel/blocos";
import { Protecao, type TextosModo } from "../modo";
import type { Cursor } from "./cursor";
import { Tentar } from "./esqueleto";
import type { Leitor } from "./leitor";
import type { Metros } from "./palco";
import { textoFalha } from "./pedidos";

export type QualExtra = "carro" | "concorrentes";
type Separador = "pilotagem" | QualExtra;

/** O que os separadores "Carro" e "Concorrentes" recebem: a volta, a janela e o cursor são os mesmos
 *  dos gráficos da pilotagem. */
export type PropsExtra = {
  extras: RespostaExtras; leitor: Leitor; modo: TextosModo; base: Arranque; url: string; lang: Locale; sep: Sep; metros: Metros;
  /** A volta escolhida, e a que está à vista (a anterior, enquanto o par da escolhida não vem). */
  escolhida: string; volta: string; par: Par | null; mapa: MapaAvancado | null; aCarregar: boolean;
  cursor: Cursor; janela: Janela | null; mudarJanela: (j: Janela | null) => void;
  escolherVolta: (rotulo: string, sem?: (n: number) => string | false) => ReactNode;
  /** O que correu mal ao pedir a volta, com "tentar outra vez". */
  estado: ReactNode;
};

/** Pilotagem | Carro | Concorrentes. Um só botão no Tab; as setas mudam de separador. */
export function Separadores({ t, todos, atual, mudar, children }: {
  t: TextosAvancado["separadores"]; todos: Separador[]; atual: Separador; mudar: (s: Separador) => void; children: ReactNode;
}) {
  const id = useId();
  const lista = useRef<HTMLDivElement>(null);
  function aoTeclar(e: KeyboardEvent) {
    const i = todos.indexOf(atual);
    const alvo = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: todos.length - 1 }[e.key];
    if (alvo === undefined || e.ctrlKey || e.metaKey || e.altKey) return;
    e.preventDefault();
    const k = (alvo + todos.length) % todos.length;
    mudar(todos[k]);
    lista.current?.querySelectorAll<HTMLElement>("[role=tab]")[k]?.focus();
  }
  return (
    <div className="flex flex-col gap-5">
      <div ref={lista} role="tablist" aria-label={t.rotulo} onKeyDown={aoTeclar} className="flex w-full gap-1 rounded-cartao bg-superficie-2 p-1 @2xl:w-fit">
        {todos.map((s) => (
          <button key={s} type="button" role="tab" id={`${id}-${s}`} aria-selected={s === atual} aria-controls={`${id}-painel`} tabIndex={s === atual ? 0 : -1}
            onClick={() => mudar(s)}
            className={`min-h-11 flex-1 cursor-pointer rounded-lg border px-2 text-base whitespace-nowrap @2xl:flex-none @2xl:px-5 ${
              s === atual ? "border-linha-forte bg-superficie font-semibold text-texto shadow-cartao" : "border-transparent text-texto-2 hover:text-texto"}`}>
            {t[s]}
          </button>
        ))}
      </div>
      <div role="tabpanel" id={`${id}-painel`} aria-labelledby={`${id}-${atual}`} className="flex flex-col gap-5">{children}</div>
    </div>
  );
}

const IMPORTAR: Record<QualExtra, () => Promise<{ default: ComponentType<PropsExtra> }>> = {
  carro: () => import("./carro"),
  concorrentes: () => import("./concorrentes"),
};

type Pronto = { extras: RespostaExtras; Ecra: ComponentType<PropsExtra> };

/** O separador escolhido. Só ao abri-lo se pedem os dados e o código dele. */
export function Extra({ qual, t, ...resto }: Omit<PropsExtra, "extras"> & { qual: QualExtra; t: TextosAvancado["separadores"] }) {
  const { leitor, modo } = resto;
  const [vindo, setVindo] = useState<Pronto | { falha: string } | null>(null);
  const [tentativa, setTentativa] = useState(0);
  useEffect(() => {
    let vivo = true;
    Promise.all([leitor.tudo(), IMPORTAR[qual]()]).then(
      ([r, m]) => vivo && setVindo("falha" in r ? { falha: r.falha } : { extras: r.dados, Ecra: m.default }),
      () => vivo && setVindo({ falha: "falhou" }),
    );
    return () => {
      vivo = false;
    };
  }, [leitor, qual, tentativa]);

  const falhou = (f: string) => (
    <Cartao>
      <div role="alert" className="flex min-h-40 flex-col items-center justify-center gap-4 text-center">
        <p>{f === "falhou" ? t.falhou : textoFalha(f, modo)}</p>
        <Tentar t={modo} onClick={() => { setVindo(null); setTentativa((n) => n + 1); }} />
      </div>
    </Cartao>
  );
  if (!vindo) return <Cartao><p role="status" className="grid min-h-40 place-items-center text-texto-2">{t.aCarregar}</p></Cartao>;
  if ("falha" in vindo) return falhou(vindo.falha);
  return (
    <Protecao key={tentativa} falha={falhou("falhou")}>
      <vindo.Ecra extras={vindo.extras} {...resto} />
    </Protecao>
  );
}
