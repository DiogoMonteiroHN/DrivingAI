"use client";

import { createContext, useContext, useState, useSyncExternalStore, type ReactNode } from "react";
import dynamic from "next/dynamic";
import { type Analise, COOKIE_ANALISE, type Locale } from "@/i18n/config";
import { Esqueleto } from "./avancado/esqueleto";

export type TextosModo = {
  rotulo: string; simples: string; avancado: string; aCarregar: string; falhou: string; limite: string; sessao: string; tentar: string;
};

// O modo vive num cookie, como o tema: o servidor já desenha a página com ele (sem saltos). A
// escolha feita nesta visita manda, para valer também nas outras sessões sem recarregar.
const EVENTO = "lapsmate-analise";
let escolha: Analise | null = null;
function subscrever(aviso: () => void) {
  window.addEventListener(EVENTO, aviso);
  return () => window.removeEventListener(EVENTO, aviso);
}

// Só chega ao browser de quem liga o modo avançado (gráficos, contas e textos).
const importar = () => import("./avancado/painel");
const Painel = dynamic(importar, { ssr: false, loading: ACarregar });

type Valor = { modo: Analise; aberto: boolean; mudar: (m: Analise) => void; lang: Locale; sessao: string; t: TextosModo };
const Contexto = createContext<Valor | null>(null);
function useModo(): Valor {
  const v = useContext(Contexto);
  if (!v) throw new Error("fora de AreaAnalise");
  return v;
}

function ACarregar() {
  return <Esqueleto><p role="status">{useModo().t.aCarregar}</p></Esqueleto>;
}

/** A página da sessão: mais larga no modo avançado, para os gráficos. */
export function AreaAnalise({ inicial, lang, sessao, t, children }: {
  inicial: Analise; lang: Locale; sessao: string; t: TextosModo; children: ReactNode;
}) {
  const modo = useSyncExternalStore<Analise>(subscrever, () => escolha ?? inicial, () => inicial);
  // Depois de aberto uma vez fica montado: ir ao simples e voltar não pede tudo outra vez.
  const [aberto, setAberto] = useState(false);
  function mudar(m: Analise) {
    escolha = m;
    setAberto(true);
    document.cookie = `${COOKIE_ANALISE}=${m}; Path=/; Max-Age=31536000; SameSite=Lax`;
    window.dispatchEvent(new Event(EVENTO));
  }
  return (
    <Contexto value={{ modo, aberto: aberto || modo === "avancado", mudar, lang, sessao, t }}>
      <div className={`mx-auto flex w-full flex-col gap-5 ${modo === "avancado" ? "max-w-7xl" : "max-w-5xl"}`}>{children}</div>
    </Contexto>
  );
}

/** Simples | Avançado, ao lado do título. */
export function Interruptor() {
  const { modo, mudar, t } = useModo();
  return (
    <div role="group" aria-label={t.rotulo} className="flex w-full gap-1 rounded-cartao bg-superficie-2 p-1 sm:w-auto">
      {(["simples", "avancado"] as const).map((m) => (
        <button key={m} type="button" aria-pressed={modo === m} onClick={() => mudar(m)}
          onPointerEnter={m === "avancado" ? () => void importar() : undefined}
          className={`min-h-11 flex-1 cursor-pointer rounded-lg border px-5 text-base whitespace-nowrap sm:flex-none ${
            modo === m ? "border-linha-forte bg-superficie font-semibold text-texto shadow-cartao" : "border-transparent text-texto-2 hover:text-texto"
          }`}>
          {t[m]}
        </button>
      ))}
    </div>
  );
}

/** O que o modo avançado mostra melhor no seu próprio sítio (mapa e curva a curva). */
export function SoNoSimples({ children }: { children: ReactNode }) {
  return <div className={useModo().modo === "avancado" ? "hidden" : "contents"}>{children}</div>;
}

export function PainelAvancado() {
  const { modo, aberto, lang, sessao, t } = useModo();
  if (!aberto) return null;
  return <div hidden={modo !== "avancado"}><Painel lang={lang} sessao={sessao} modo={t} /></div>;
}
