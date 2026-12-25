"use client";

import { Component, createContext, useContext, useEffect, useState, useSyncExternalStore, type ReactNode } from "react";
import { type Analise, COOKIE_ANALISE, type Locale } from "@/i18n/config";
import { Esqueleto, Falhou } from "./avancado/esqueleto";

export type TextosModo = {
  rotulo: string; simples: string; avancado: string; painel: string;
  aCarregar: string; falhou: string; limite: string; sessao: string; tentar: string;
};

// O modo vive num cookie, como o tema: o servidor já desenha a página com ele (sem saltos). A
// escolha feita nesta visita manda, para valer também nas outras sessões sem recarregar.
const EVENTO = "lapsmate-analise";
let escolha: Analise | null = null;
function subscrever(aviso: () => void) {
  window.addEventListener(EVENTO, aviso);
  return () => window.removeEventListener(EVENTO, aviso);
}

// Só chega ao browser de quem liga o modo avançado (gráficos, contas e textos). Sem next/dynamic:
// se o ficheiro não chegar (rede, ou versão nova do site com a página aberta), isso é um cartão
// com "tentar outra vez", nunca a página toda em erro.
type TipoPainel = typeof import("./avancado/painel").default;
let pronto: TipoPainel | null = null;
const importar = () => import("./avancado/painel").then((m) => (pronto = m.default));

/** O que a página simples mostra e o modo avançado tem melhor no seu próprio sítio. */
export type Peca = "mapa" | "curvas";
const NENHUMA: readonly Peca[] = [];
const TODAS: readonly Peca[] = ["mapa", "curvas"];

type Valor = {
  modo: Analise; aberto: boolean; mudar: (m: Analise) => void; lang: Locale; sessao: string; t: TextosModo;
  /** O que o modo avançado não consegue mostrar: aí fica o da página simples. */
  faltam: readonly Peca[]; mudarFaltam: (p: readonly Peca[]) => void;
};
const Contexto = createContext<Valor | null>(null);
function useModo(): Valor {
  const v = useContext(Contexto);
  if (!v) throw new Error("fora de AreaAnalise");
  return v;
}

/** A página da sessão: mais larga no modo avançado, para os gráficos. */
export function AreaAnalise({ inicial, lang, sessao, t, children }: {
  inicial: Analise; lang: Locale; sessao: string; t: TextosModo; children: ReactNode;
}) {
  const modo = useSyncExternalStore<Analise>(subscrever, () => escolha ?? inicial, () => inicial);
  // Depois de aberto uma vez fica montado: ir ao simples e voltar não pede tudo outra vez.
  const [aberto, setAberto] = useState(false);
  const [faltam, mudarFaltam] = useState<readonly Peca[]>(NENHUMA);
  function mudar(m: Analise) {
    escolha = m;
    setAberto(true);
    document.cookie = `${COOKIE_ANALISE}=${m}; Path=/; Max-Age=31536000; SameSite=Lax`;
    window.dispatchEvent(new Event(EVENTO));
  }
  return (
    <Contexto value={{ modo, aberto: aberto || modo === "avancado", mudar, lang, sessao, t, faltam, mudarFaltam }}>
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
          onPointerEnter={m === "avancado" ? () => void importar().catch(() => {}) : undefined}
          className={`min-h-11 flex-1 cursor-pointer rounded-lg border px-5 text-base whitespace-nowrap sm:flex-none ${
            modo === m ? "border-linha-forte bg-superficie font-semibold text-texto shadow-cartao" : "border-transparent text-texto-2 hover:text-texto"
          }`}>
          {t[m]}
        </button>
      ))}
    </div>
  );
}

/** Mapa e curva a curva da página simples: saem quando o modo avançado os mostra (e enquanto
 *  carrega), ficam se ele não os tiver. */
export function SoNoSimples({ o, children }: { o: Peca; children: ReactNode }) {
  const { modo, faltam } = useModo();
  return <div className={modo === "avancado" && !faltam.includes(o) ? "hidden" : "contents"}>{children}</div>;
}

export function PainelAvancado() {
  const { modo, aberto, lang, sessao, t, mudarFaltam } = useModo();
  const [erros, setErros] = useState(0);
  if (!aberto) return null;
  return (
    <div hidden={modo !== "avancado"} data-avancado tabIndex={-1} role="region" aria-label={t.painel} className="@container outline-none">
      <Protecao key={erros} falha={<FalhouTudo t={t} avisar={mudarFaltam} aoTentar={() => setErros((n) => n + 1)} />}>
        <Carregar lang={lang} sessao={sessao} t={t} avisar={mudarFaltam} />
      </Protecao>
    </div>
  );
}

type Avisar = (faltam: readonly Peca[]) => void;

/** Um erro a desenhar os gráficos fica aqui dentro: o resto da sessão continua a ver-se. */
export class Protecao extends Component<{ falha: ReactNode; children: ReactNode }, { erro: boolean }> {
  state = { erro: false };
  static getDerivedStateFromError() {
    return { erro: true };
  }
  render() {
    return this.state.erro ? this.props.falha : this.props.children;
  }
}

function FalhouTudo({ t, avisar, aoTentar }: { t: TextosModo; avisar: Avisar; aoTentar: () => void }) {
  useEffect(() => {
    avisar(TODAS);
    return () => avisar(NENHUMA);
  }, [avisar]);
  return <Falhou texto={t.falhou} t={t} aoTentar={aoTentar} />;
}

function Carregar({ lang, sessao, t, avisar }: { lang: Locale; sessao: string; t: TextosModo; avisar: Avisar }) {
  const [Painel, setPainel] = useState<TipoPainel | null>(() => pronto);
  const [falhou, setFalhou] = useState(false);
  const [tentativa, setTentativa] = useState(0);
  useEffect(() => {
    if (Painel) return;
    let vivo = true;
    importar().then((P) => vivo && setPainel(() => P)).catch(async () => {
      // Um ficheiro que falhou uma vez pode já não voltar a ser pedido: se o site responde,
      // recarrega-se a página (o modo está no cookie).
      if (tentativa > 0 && (await fetch(location.href, { method: "HEAD", cache: "no-store" }).then((r) => r.ok, () => false))) return location.reload();
      if (vivo) setFalhou(true);
    });
    return () => {
      vivo = false;
    };
  }, [Painel, tentativa]);
  if (falhou) return <FalhouTudo t={t} avisar={avisar} aoTentar={() => { setFalhou(false); setTentativa((n) => n + 1); }} />;
  if (!Painel) return <Esqueleto><p role="status">{t.aCarregar}</p></Esqueleto>;
  return <Painel lang={lang} sessao={sessao} modo={t} avisar={avisar} />;
}
