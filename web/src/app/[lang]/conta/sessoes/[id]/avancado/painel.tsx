"use client";

import Link from "next/link";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ArrowRight, TriangleAlert } from "lucide-react";
import { HTML_LANG, SEP_DECIMAL, type Locale } from "@/i18n/config";
import {
  aQueAbre, expandirPar, fimDoTroco, janelaDoTroco, type Arranque, type CurvaAvancada, type Janela, type MapaAvancado, type Par, type Referencia, type RespostaPar, type TextosAvancado,
} from "@/lib/avancado-grafico";
import { deltaMs, tempoVolta } from "@/lib/tempos";
import { AtribuicaoOsm } from "../../../../_painel/atribuicao-osm";
import { Cartao } from "../../../../_painel/blocos";
import type { Peca, TextosModo } from "../modo";
import { criarCursor } from "./cursor";
import { Esqueleto, Falhou, Tentar } from "./esqueleto";
import { corDif, Graficos } from "./graficos";
import { MapaCursor } from "./mapa-cursor";
import { Consumo, CurvasDetalhe, Legenda, NumerosVoltas } from "./tabelas";

type Escolha = { a: string; b: string };
const refTexto = (r: Referencia | null | undefined) => (r ? `${r.origem}:${r.id}` : "");
const MAX_CACHE = 12;
/** Tempo máximo à espera de uma resposta, e pausa antes de pedir: com as setas do teclado
 *  passa-se por muitas voltas, e só interessa aquela onde se para. */
const PEDIDO_MAX_MS = 20_000;
const PAUSA_ESCOLHA_MS = 300;

/** O modo avançado da sessão. Pede os dados ao abrir; trocar de volta só traz esse par. `avisar`:
 *  o que não se consegue mostrar aqui e a página simples mostra (o mapa, as curvas). */
export default function Painel({ lang, sessao, modo, avisar }: {
  lang: Locale; sessao: string; modo: TextosModo; avisar: (faltam: readonly Peca[]) => void;
}) {
  const url = `/${lang}/conta/sessoes/${sessao}/avancado`;
  const [base, setBase] = useState<Arranque | null>(null);
  const [falhou, setFalhou] = useState<string | null>(null);
  const [tentativa, setTentativa] = useState(0);
  useEffect(() => {
    const c = new AbortController();
    pedir<Arranque>(url, c.signal).then((r) => {
      if (c.signal.aborted) return;
      if ("falha" in r) setFalhou(r.falha);
      else setBase(r.dados);
    });
    return () => c.abort();
  }, [url, tentativa]);
  useEffect(() => {
    if (!falhou) return;
    avisar(["mapa", "curvas"]);
    return () => avisar([]);
  }, [falhou, avisar]);

  if (falhou) return <Falhou texto={textoFalha(falhou, modo)} t={modo} aoTentar={() => { setFalhou(null); setTentativa((n) => n + 1); }} />;
  if (!base) return <Esqueleto><p role="status">{modo.aCarregar}</p></Esqueleto>;
  return <Aberto base={base} url={url} lang={lang} modo={modo} avisar={avisar} />;
}

/** `esperaS`: com pedidos a mais, quantos segundos faltam para o seguinte. */
async function pedir<T>(url: string, signal: AbortSignal): Promise<{ dados: T } | { falha: string; esperaS: number }> {
  const c = new AbortController();
  const parar = () => c.abort();
  signal.addEventListener("abort", parar);
  const relogio = setTimeout(parar, PEDIDO_MAX_MS);
  try {
    const r = await fetch(url, { signal: c.signal });
    const j = (await r.json()) as T & { erro?: string | null };
    return r.ok ? { dados: j } : { falha: j.erro ?? "falhou", esperaS: Number(r.headers.get("Retry-After")) || 60 };
  } catch {
    return { falha: "falhou", esperaS: 0 };
  } finally {
    clearTimeout(relogio);
    signal.removeEventListener("abort", parar);
  }
}
const pausa = (ms: number) => new Promise((f) => setTimeout(f, ms));
const textoFalha = (f: string, t: TextosModo) => (f === "limite" ? t.limite : f === "sessao" || f === "2fa" ? t.sessao : t.falhou);

type Vista = { par: Par; mapa: MapaAvancado | null };
const vistaDe = (r: RespostaPar): Vista | null => (r.par ? { par: expandirPar(r.par), mapa: r.mapa } : null);

/** O cursor abre na curva onde mais se perde (ou na primeira). */
const curvaDeAbertura = (p: Par | undefined) =>
  p?.curvas.reduce<CurvaAvancada | null>((m, c) => (!m || (c.difMs ?? -Infinity) > (m.difMs ?? -Infinity) ? c : m), null) ?? null;

function Aberto({ base, url, lang, modo, avisar }: {
  base: Arranque; url: string; lang: Locale; modo: TextosModo; avisar: (faltam: readonly Peca[]) => void;
}) {
  const t = base.textos;
  const sep = SEP_DECIMAL[lang];
  const metros = useMemo(() => {
    const f = new Intl.NumberFormat(HTML_LANG[lang], { maximumFractionDigits: 0 });
    return (d: number, unidade = true) => (unidade ? t.graficos.metros.replace("{m}", f.format(d)) : f.format(d));
  }, [lang, t]);

  const [vista, setVista] = useState<Vista | null>(() => vistaDe(base));
  const [escolha, setEscolha] = useState<Escolha>(() => ({
    a: vista?.par.a.id ?? base.voltas.find((v) => v.tele)?.id ?? "", b: refTexto(vista?.par.b?.ref),
  }));
  const [falha, setFalha] = useState<string | null>(base.erro);
  const [aCarregar, setACarregar] = useState(false);
  /** Pedidos a mais: segundos até esta escolha se pedir sozinha. */
  const [espera, setEspera] = useState<number | null>(null);
  /** Escolheu ver a volta sozinha: mudar de volta não volta a pôr uma comparação. */
  const [sozinha, setSozinha] = useState(false);
  const [janela, setJanela] = useState<Janela | null>(null);
  const [cursor] = useState(() => criarCursor(curvaDeAbertura(vista?.par)?.apice ?? 0));
  const cache = useRef(new Map<string, Vista>());
  const pedido = useRef<AbortController | null>(null);
  const palco = useRef<HTMLDivElement>(null);
  const seccao = useRef<HTMLDivElement>(null);
  useEffect(() => () => pedido.current?.abort(), []);

  async function escolher(nova: Escolha) {
    const chave = `${nova.a}|${nova.b}`;
    if (vista) cache.current.set(`${vista.par.a.id}|${refTexto(vista.par.b?.ref)}`, vista);
    pedido.current?.abort();
    setEscolha(nova);
    setFalha(null);
    setEspera(null);
    const feito = cache.current.get(chave);
    if (feito) {
      setVista(feito);
      setACarregar(false);
      return;
    }
    const c = new AbortController();
    pedido.current = c;
    setACarregar(true);
    const pede = async () => (c.signal.aborted ? null
      : pedir<RespostaPar>(`${url}?a=${nova.a}${nova.b ? `&b=${encodeURIComponent(nova.b)}` : ""}`, c.signal));
    await pausa(PAUSA_ESCOLHA_MS);
    let r = await pede();
    while (r && "falha" in r && r.falha === "limite" && !c.signal.aborted) {
      setEspera(r.esperaS);
      await pausa(r.esperaS * 1000);
      r = await pede();
    }
    if (!r || c.signal.aborted) return;
    setEspera(null);
    setACarregar(false);
    const v = "dados" in r ? vistaDe(r.dados) : null;
    if (!v) return setFalha("falha" in r ? r.falha : "falhou");
    if (cache.current.size >= MAX_CACHE) cache.current.delete(cache.current.keys().next().value as string);
    cache.current.set(chave, v);
    setVista(v);
  }

  const servem = base.voltas.filter((v) => v.valida && v.ms && v.tele);
  const melhorMs = servem.length ? Math.min(...servem.map((v) => v.ms as number)) : null;
  const fora = (["m", "e", "o"] as const).map((o) => ({ o, lista: base.fora[o] }));
  function mudarA(a: string) {
    // A volta de comparação não pode ser a mesma: fica a melhor das outras.
    const outra = [...servem].sort((x, y) => (x.ms as number) - (y.ms as number)).find((v) => v.id !== a);
    const minha = aQueAbre(base.fora.m);
    const b = sozinha ? "" : escolha.b === `s:${a}` || !escolha.b ? (outra ? `s:${outra.id}` : minha ? `m:${minha.id}` : "") : escolha.b;
    void escolher({ a, b });
  }

  /** Mostra um troço nos gráficos e leva lá quem carregou. */
  function mostrar(j: Janela, d: number) {
    setJanela(j);
    cursor.mudar(d);
    const calma = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    seccao.current?.scrollIntoView({ block: "start", behavior: calma ? "auto" : "smooth" });
    palco.current?.focus({ preventScroll: true });
  }

  // Sem esta escolha, não se mostra a anterior como se fosse ela.
  const par = falha ? null : vista?.par ?? null;
  const [semMapa, semCurvas] = [!par || !vista?.mapa, !par?.curvas.length];
  useEffect(() => {
    avisar([...(semMapa ? ["mapa" as const] : []), ...(semCurvas ? ["curvas" as const] : [])]);
    return () => avisar([]);
  }, [semMapa, semCurvas, avisar]);

  if (!base.voltas.some((v) => v.tele)) {
    return (
      <div className="flex flex-col gap-5">
        <Cartao><p>{t.comparar.semVoltas}</p></Cartao>
        <Fim base={base} sep={sep} />
      </div>
    );
  }
  const haComQuem = servem.some((v) => v.id !== escolha.a) || fora.some((f) => f.lista.length > 0);
  const semPar = haComQuem ? t.engenheiro.escolhe : `${base.condicaoConhecida && !base.falhaMinhas ? `${t.comparar.semNinguem} ` : ""}${t.engenheiro.sozinha}`;
  const caixa = "min-h-11 w-full rounded-lg border border-linha-forte bg-superficie px-3 text-base";
  const textoErro = falha && (falha in t.comparar ? (t.comparar as unknown as Record<string, string>)[falha] : textoFalha(falha, modo));
  return (
    <div className="flex flex-col gap-5">
      <div className={`grid grid-cols-1 gap-5 ${par ? "@4xl:grid-cols-[minmax(0,1fr)_24rem]" : ""}`}>
        {par && <Engenheiro par={par} semPar={semPar} t={t} aCarregar={aCarregar} sep={sep} mostrar={mostrar} />}
        <Cartao titulo={t.comparar.titulo} idTitulo="avancado-comparar">
          <div className="grid grid-cols-1 gap-3 @2xl:grid-cols-2 @4xl:grid-cols-1">
            <label className="flex flex-col gap-1 text-sm text-texto-2">
              {t.comparar.volta}
              <select className={caixa} value={escolha.a} onChange={(e) => mudarA(e.target.value)}>
                {base.voltas.map((v) => (
                  <option key={v.id} value={v.id} disabled={!v.tele}>
                    {t.comparar.opcaoVolta.replace("{n}", String(v.n)).replace("{tempo}", v.ms ? tempoVolta(v.ms, sep) : t.comparar.semTempo)}
                    {[!v.tele && t.comparar.semTelemetria, !v.valida && t.comparar.anulada, v.valida && v.ms !== null && v.ms === melhorMs && t.comparar.melhor]
                      .filter(Boolean).map((x) => ` · ${x}`).join("")}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-sm text-texto-2">
              {t.comparar.com}
              <select className={caixa} value={escolha.b} onChange={(e) => { setSozinha(!e.target.value); void escolher({ ...escolha, b: e.target.value }); }}>
                <option value="">{t.comparar.ninguem}</option>
                {servem.some((v) => v.id !== escolha.a) && (
                  <optgroup label={t.comparar.grupos.s}>
                    {servem.filter((v) => v.id !== escolha.a).map((v) => (
                      <option key={v.id} value={`s:${v.id}`}>
                        {t.comparar.opcaoVolta.replace("{n}", String(v.n)).replace("{tempo}", tempoVolta(v.ms, sep))}{v.ms === melhorMs ? ` · ${t.comparar.melhor}` : ""}
                      </option>
                    ))}
                  </optgroup>
                )}
                {fora.map(({ o, lista }) => lista.length > 0 && (
                  <optgroup key={o} label={t.comparar.grupos[o]}>
                    {lista.map((v, i) => (
                      <option key={v.id} value={`${o}:${v.id}`}>
                        {t.comparar.opcao.replace("{tempo}", tempoVolta(v.ms, sep)).replace("{nome}", () => v.nome)}
                        {o === "m" && i === 0 && (melhorMs === null || v.ms < melhorMs) ? ` · ${t.comparar.minhaMelhor}` : ""}
                      </option>
                    ))}
                  </optgroup>
                ))}
              </select>
            </label>
          </div>
          {espera !== null && <p role="status">{t.comparar.espera.replace("{s}", String(espera))}</p>}
          {textoErro && (
            <div role="alert" className="flex flex-col items-start gap-2">
              <p>{textoErro}</p>
              {!(falha as string in t.comparar) && <Tentar t={modo} onClick={() => void escolher(escolha)} />}
            </div>
          )}
          <div className="flex flex-col gap-2 text-sm text-texto-3">
            <p>{base.contexto}</p>
            {base.falhaMinhas && <p>{t.comparar.falhaMinhas}</p>}
            {base.falhaOutros ? <p>{t.comparar.falhaOutros}</p>
              : base.condicaoConhecida && base.fora.e.length + base.fora.o.length === 0 && <SemOutros lang={lang} t={t.comparar} cortada={base.abertasCortadas} />}
          </div>
        </Cartao>
      </div>
      {par && (
        <div ref={seccao} aria-busy={aCarregar} className={`flex scroll-mt-4 flex-col gap-5 ${aCarregar ? "opacity-50" : ""}`}>
          <Cartao titulo={t.graficos.titulo} idTitulo="avancado-graficos">
            <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
              <p className="text-sm text-texto-3">{t.graficos.texto}{!par.canaisA.vo && ` ${t.graficos.semVolante}`}</p>
              <Legenda par={par} />
            </div>
            <div className="grid grid-cols-1 gap-6 @4xl:grid-cols-[minmax(0,1fr)_19rem]">
              <Graficos par={par} mapa={vista?.mapa ?? null} cursor={cursor} janela={janela} mudarJanela={setJanela} t={t.graficos} sep={sep} palco={palco} metros={metros} />
              <aside className="flex flex-col gap-5 @4xl:sticky @4xl:top-4 @4xl:self-start">
                {vista?.mapa && (
                  <div className="hidden @4xl:block">
                    <MapaCursor mapa={vista.mapa} comprimentoM={par.comprimentoM} curvas={par.curvas} janela={janela} cursor={cursor} rotulo={t.graficos.mapa} />
                  </div>
                )}
                <section aria-labelledby="avancado-numeros" className="flex flex-col gap-2">
                  <h3 id="avancado-numeros" className="font-titulo text-xl font-bold">{t.numeros.titulo}</h3>
                  <NumerosVoltas par={par} t={t.numeros} sep={sep} />
                </section>
              </aside>
            </div>
            <p id="avancado-teclado" className="hidden text-sm text-texto-3 @4xl:block">{t.graficos.teclado}</p>
            {base.osm && <AtribuicaoOsm t={base.osm} curvas />}
          </Cartao>
          <Cartao titulo={t.curvas.titulo} idTitulo="avancado-curvas">
            <CurvasDetalhe par={par} oficiais={!!base.osm} t={t.curvas} sep={sep} ver={(c) => mostrar(janelaDoTroco(c, par.comprimentoM), c.apice)} />
          </Cartao>
        </div>
      )}
      <Fim base={base} sep={sep} />
    </div>
  );
}

/** Uma frase sobre como arranjar outros pilotos com quem comparar, com os dois sítios onde.
 *  `cortada`: só se viram as voltas abertas mais rápidas desta pista. */
function SemOutros({ lang, t, cortada }: { lang: Locale; t: TextosAvancado["comparar"]; cortada: boolean }) {
  const sitios: Record<string, ReactNode> = {
    "{equipa}": <Link key="e" className="underline" href={`/${lang}/conta/equipa`}>{t.equipa}</Link>,
    "{abertas}": <Link key="o" className="underline" href={`/${lang}/biblioteca/voltas`}>{t.abertas}</Link>,
  };
  return <p>{(cortada ? t.semOutrosCortada : t.semOutros).split(/(\{equipa\}|\{abertas\})/).map((x) => sitios[x] ?? x)}</p>;
}

/** "0,15 s" nunca parte a linha entre o número e a unidade. */
const comUnidades = (s: string) => s.replace(/(\d) (?=(?:s|m|km\/h)(?![\p{L}\d]))/gu, "$1\u00a0");

function Engenheiro({ par, semPar, t, aCarregar, sep, mostrar }: {
  par: Par; semPar: string; t: TextosAvancado; aCarregar: boolean; sep: "," | "."; mostrar: (j: Janela, d: number) => void;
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

function Fim({ base, sep }: { base: Arranque; sep: "," | "." }) {
  const t = base.textos;
  return (
    <>
      <Cartao titulo={t.consumo.titulo} idTitulo="avancado-consumo">
        <Consumo consumo={base.consumo} compostos={base.compostos} t={t.consumo} sep={sep} />
      </Cartao>
      <p className="text-sm text-texto-3">{t.falta}</p>
    </>
  );
}
