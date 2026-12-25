"use client";

import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode, type Ref } from "react";
import { ChevronLeft, ChevronRight, ZoomIn, ZoomOut } from "lucide-react";
import {
  area, curvaEm, curvaVizinha, difCurta, difDesde, escalaDif, IGUAL_MS, indiceEm, janela as fazerJanela, janelaDoTroco, linha, marcas, MEIA_JANELA_M, nomeDaCurva,
  numerosNaPista, valorEm,
  type Canais, type CurvaAvancada, type Janela, type MapaAvancado, type Par, type Serie, type TextosAvancado,
} from "@/lib/avancado-grafico";
import { deltaMs, type Sep } from "@/lib/tempos";
import { type Cursor, useCursor } from "./cursor";
import { MapaCursor } from "./mapa-cursor";

type T = TextosAvancado["graficos"];

/** O traço de cada volta, também nas legendas e nas tabelas: a escolhida cheia na cor do texto, a
 *  de comparação tracejada em cobre. Distinguem-se sem cor. */
export function Traco({ b = false }: { b?: boolean }) {
  return (
    <svg aria-hidden width="20" height="8" viewBox="0 0 20 8" className="inline-block shrink-0">
      <line x1="0" y1="4" x2="20" y2="4" stroke={b ? "var(--cobre)" : "var(--texto)"} strokeWidth={b ? 2 : 2.5} strokeDasharray={b ? "5 3" : undefined} />
    </svg>
  );
}

/** Vermelho = atrás, verde = à frente. Só em números de 24 px ou mais (contraste, BRAND-BOOK
 *  §4.4); nos pequenos a cor vai numa marca ao lado e o número fica na cor do texto. */
export const corDif = (ms: number) => (Math.abs(ms) < IGUAL_MS ? "text-texto-2" : ms > 0 ? "text-vermelho-dado" : "text-verde");
const fundoDif = (ms: number) => (Math.abs(ms) < IGUAL_MS ? "bg-linha-forte" : ms > 0 ? "bg-vermelho-dado" : "bg-verde");
export const Marca = ({ ms }: { ms: number }) => <span aria-hidden className={`inline-block size-2.5 shrink-0 ${fundoDif(ms)}`} />;

type Canal = {
  id: "dif" | "v" | "ac" | "tr" | "mu" | "vo";
  altura: string;
  min: number; max: number;
  /** Linhas da grelha, com o texto que fica à esquerda. */
  grelha: { v: number; texto: string }[];
};

/** Os gráficos de duas voltas por distância na pista, uns por baixo dos outros, com um só cursor.
 *  Ampliar muda só a janela do desenho; nada se anima. */
export function Graficos({ par, mapa, cursor, janela, mudarJanela, t, sep, palco, metros }: {
  par: Par; mapa: MapaAvancado | null; cursor: Cursor; janela: Janela | null; mudarJanela: (j: Janela | null) => void;
  t: T; sep: Sep; palco: Ref<HTMLDivElement>; metros: (d: number, unidade?: boolean) => string;
}) {
  const { passo, comprimentoM, curvas, canaisA: A, canaisB: B } = par;
  const j = useMemo(() => janela ?? { de: 0, ate: comprimentoM }, [janela, comprimentoM]);
  const centrada = janela && curvas.find((c) => janela.desde === c.w0 && janela.ate === janelaDoTroco(c, comprimentoM).ate);
  const desde = janela?.desde ?? janela?.de ?? 0;
  const dif = useMemo(() => par.dif && (janela ? difDesde(par.dif, passo, desde) : par.dif), [par.dif, janela, passo, desde]);

  const canais = useMemo<Canal[]>(() => {
    const out: Canal[] = [];
    if (dif) {
      const e = escalaDif(dif, passo, j);
      const p = [50, 100, 200, 500, 1000, 2000, 5000, 10_000, 20_000].find((x) => (e.max - e.min) / x <= 4) ?? 60_000;
      const g: Canal["grelha"] = [];
      for (let v = Math.ceil(e.min / p) * p; v <= e.max; v += p) g.push({ v, texto: v === 0 ? "0" : `${v > 0 ? "+" : "−"}${segundosCurtos(v, sep)}` });
      out.push({ id: "dif", altura: "h-16 @4xl:h-24", ...e, grelha: g });
    }
    const vel = [...A.v, ...(B?.v ?? [])].filter((v): v is number => v !== null);
    const [v0, v1] = [Math.floor(vel.reduce((a, b) => Math.min(a, b), 300) / 50) * 50, Math.ceil((vel.reduce((a, b) => Math.max(a, b), 0) + 5) / 50) * 50];
    out.push({ id: "v", altura: "h-32 @4xl:h-44", min: v0, max: v1, grelha: [100, 200, 300, 400].filter((v) => v > v0 && v < v1).map((v) => ({ v, texto: String(v) })) });
    const pedal = { min: -4, max: 104, altura: "h-12 @4xl:h-14", grelha: [{ v: 0, texto: "0" }, { v: 100, texto: "100" }] };
    out.push({ id: "ac", ...pedal }, { id: "tr", ...pedal });
    const mud = Math.max(6, ...new Set([...A.mu, ...(B?.mu ?? [])].filter((v): v is number => v !== null)));
    out.push({ id: "mu", altura: "h-12 @4xl:h-14", min: 0.5, max: mud + 0.5, grelha: (mud >= 8 ? [2, 5, 8] : [2, 4, 6]).map((v) => ({ v, texto: String(v) })) });
    if (A.vo || B?.vo) {
      const m = Math.ceil(Math.max(20, ...new Set([...(A.vo ?? []), ...(B?.vo ?? [])].map((v) => Math.abs(v ?? 0)))) / 10) * 10;
      out.push({ id: "vo", altura: "h-12 @4xl:h-14", min: -m, max: m, grelha: [{ v: 0, texto: "0" }] });
    }
    return out;
  }, [dif, passo, j, A, B, sep]);

  // Rato: arrastar escolhe um troço para ampliar. Dedo: anda com o cursor (para cima e para baixo
  // é a página que anda).
  const area_ = useRef<HTMLDivElement>(null);
  const inicio = useRef<number | null>(null);
  const antes = useRef(0);
  const [selecao, setSelecao] = useState<Janela | null>(null);
  const metroEm = (e: PointerEvent) => {
    const r = area_.current?.getBoundingClientRect();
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

  const botao = "inline-flex min-h-11 min-w-11 cursor-pointer items-center justify-center gap-2 rounded-lg border border-linha-forte px-3 text-sm whitespace-nowrap hover:bg-superficie-2";
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <Fichas curvas={curvas} janela={janela} t={t} sep={sep} total={par.b ? par.totalMs : null} mudar={(c) => {
        if (c) mover(c.apice);
        mudarJanela(c && janelaDoTroco(c, comprimentoM));
      }} atual={centrada ?? null} />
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
          <button type="button" className={botao} aria-label={t.anterior} title={t.anterior} onClick={() => irACurva(curvaVizinha(curvas, cursor.ler(), -1))} disabled={!curvas.length}>
            <ChevronLeft aria-hidden size={18} strokeWidth={1.75} />
          </button>
          <button type="button" className={`${botao} flex-1 @2xl:min-w-36 @2xl:flex-none`} onClick={ampliar}>
            {janela ? <ZoomOut aria-hidden size={18} strokeWidth={1.75} /> : <ZoomIn aria-hidden size={18} strokeWidth={1.75} />}
            {janela ? t.voltaToda : t.ampliar}
          </button>
          <button type="button" className={botao} aria-label={t.seguinte} title={t.seguinte} onClick={() => irACurva(curvaVizinha(curvas, cursor.ler(), 1))} disabled={!curvas.length}>
            <ChevronRight aria-hidden size={18} strokeWidth={1.75} />
          </button>
        </div>
      </div>
      <Palco cursor={cursor} par={par} dif={dif} t={t} sep={sep} metros={metros} palco={palco} ampliado={!!janela}
        onKeyDown={aoTeclar} onPointerDown={aoCarregar} onPointerMove={aoMexer} onPointerUp={aoLargar} onPointerCancel={aoCancelar}>
        <NumerosCurvas curvas={curvas} j={j} area={area_} />
        {canais.map((c) => (
          <div key={c.id}>
            <CabecaCanal c={c} par={par} dif={dif} cursor={cursor} t={t} sep={sep} />
            <div className={`relative ml-9 border-y border-linha ${c.altura}`}>
              {c.grelha.map((g) => (
                <span key={g.v} aria-hidden className="absolute right-full mr-1.5 -translate-y-1/2 text-xs leading-none text-texto-3 tabular-nums"
                  style={{ top: `${topo(g.v, c)}%` }}>{g.texto}</span>
              ))}
              <Tracos c={c} par={par} dif={dif} j={j} />
              {selecao && (
                <span aria-hidden className="absolute inset-y-0 border-x border-texto bg-texto/10"
                  style={{ left: `${pct(selecao.de, j)}%`, right: `${100 - pct(selecao.ate, j)}%` }} />
              )}
              <LinhaCursor cursor={cursor} j={j} />
            </div>
          </div>
        ))}
        <div aria-hidden className="relative ml-9 h-5 text-xs text-texto-3 tabular-nums">
          {marcas(j).map((d) => {
            const x = pct(d, j);
            return <span key={d} className={`absolute top-1 whitespace-nowrap ${x < 4 ? "" : x > 96 ? "-translate-x-full" : "-translate-x-1/2"}`} style={{ left: `${x}%` }}>{metros(d, false)}</span>;
          })}
        </div>
        <p aria-hidden className="ml-9 text-xs text-texto-3">{t.meta}</p>
      </Palco>
    </div>
  );
}

const pct = (d: number, j: Janela) => ((d - j.de) / (j.ate - j.de)) * 100;
const topo = (v: number, c: { min: number; max: number }) => (1 - (v - c.min) / (c.max - c.min)) * 100;
/** 500 → "0,5"; 50 → "0,05" (marcas do eixo, sem zeros a mais). */
const segundosCurtos = (ms: number, sep: Sep) => String(Math.abs(ms) / 1000).replace(".", sep);

/** As curvas em botões: tocar amplia; tocar outra vez na mesma volta à volta toda. */
function Fichas({ curvas, atual, janela, t, sep, total, mudar }: {
  curvas: CurvaAvancada[]; atual: CurvaAvancada | null; janela: Janela | null; t: T; sep: Sep; total: number | null; mudar: (c: CurvaAvancada | null) => void;
}) {
  const css = (sim: boolean) =>
    `flex min-h-11 min-w-14 shrink-0 cursor-pointer flex-col items-center justify-center overflow-hidden rounded-lg border leading-tight ${
      sim ? "border-texto bg-superficie-2 text-texto" : "border-linha text-texto-2 hover:border-linha-forte hover:text-texto"}`;
  const valor = (ms: number | null) => ms !== null && (
    <>
      <span className="px-2 text-xs text-texto-2 tabular-nums">{difCurta(ms, sep)}</span>
      <span aria-hidden className={`mt-1 h-1 w-full ${fundoDif(ms)}`} />
    </>
  );
  // A curva escolhida fica à vista na fila (só anda a fila, nunca a página).
  const fila = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const f = fila.current;
    const b = f?.querySelector<HTMLElement>("[aria-pressed=true]");
    if (f && b) f.scrollLeft = b.offsetLeft - (f.clientWidth - b.offsetWidth) / 2;
  }, [atual, janela]);
  return (
    <div ref={fila} role="group" aria-label={t.curvas} className="relative -mx-4 flex gap-1.5 overflow-x-auto px-4 pb-1 sm:-mx-5 sm:px-5 @4xl:mx-0 @4xl:flex-wrap @4xl:px-0">
      <button type="button" aria-pressed={!janela} className={css(!janela)} onClick={() => mudar(null)}>
        <span className="mt-1 px-2 text-sm font-semibold whitespace-nowrap">{t.voltaToda}</span>
        {valor(total)}
      </button>
      {curvas.map((c) => (
        <button key={c.curva} type="button" aria-pressed={atual?.curva === c.curva} className={css(atual?.curva === c.curva)}
          onClick={() => mudar(atual?.curva === c.curva ? null : c)}>
          <span className="mt-1 px-2 font-titulo text-lg leading-none font-bold"><span className="sr-only">{t.curva.replace("{n}", "")}</span>{nomeDaCurva(c)}</span>
          {valor(c.difMs)}
        </button>
      ))}
    </div>
  );
}

const onde = (curvas: CurvaAvancada[], d: number, t: T) => {
  const c = curvaEm(curvas, d);
  return c ? t.curva.replace("{n}", nomeDaCurva(c)) : t.reta;
};
const palavra = (ms: number, t: T) => (Math.abs(ms) < 1 ? t.igual : ms > 0 ? t.atras : t.frente);

/** Onde está o cursor e quanto vai de diferença. Sempre duas linhas de uma linha só: ao andar com
 *  o cursor os gráficos por baixo não saltam. */
function Onde({ cursor, curvas, dif, passo, t, sep, metros, ampliado }: {
  cursor: Cursor; curvas: CurvaAvancada[]; dif: Serie | null; passo: number; t: T; sep: Sep; metros: (d: number, unidade?: boolean) => string; ampliado: boolean;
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

/** O conjunto dos gráficos: um só controlo para o teclado e para leitores de ecrã, que ouvem o
 *  sítio e os valores das duas voltas. */
function Palco({ cursor, par, dif, t, sep, metros, palco, ampliado, children, ...eventos }: {
  cursor: Cursor; par: Par; dif: Serie | null; t: T; sep: Sep; metros: (d: number, unidade?: boolean) => string; palco: Ref<HTMLDivElement>;
  ampliado: boolean; children: ReactNode;
} & Pick<React.HTMLAttributes<HTMLDivElement>, "onKeyDown" | "onPointerDown" | "onPointerMove" | "onPointerUp" | "onPointerCancel">) {
  const d = useCursor(cursor);
  const i = indiceEm(d, par.passo, par.canaisA.v.length);
  const ms = dif && valorEm(dif, par.passo, d);
  // Volta a volta, com o nome: "Volta 4: Velocidade 212 km/h, Acelerador 100 %…".
  const lido = ([[par.a.nome, par.canaisA], [par.b?.nome, par.canaisB]] as const).flatMap(([nome, c]) => (c ? [
    `${nome}: ${(["v", "ac", "tr", "mu", "vo"] as const).filter((id) => c[id]).map((id) => `${t[id]} ${ler(c, id, i, t)} ${UNIDADE[id]}`.trim()).join(", ")}`,
  ] : []));
  return (
    <div ref={palco} tabIndex={0} role="slider" aria-label={t.posicao} aria-valuemin={0} aria-valuemax={par.comprimentoM} aria-valuenow={d}
      aria-valuetext={[`${onde(par.curvas, d, t)}, ${metros(d)}`, ...(ms === null ? [] : [`${deltaMs(ms, sep)} s, ${palavra(ms, t)}${ampliado ? ` ${t.desdeAqui}` : ""}`]), ...lido].join("; ")}
      aria-describedby="avancado-teclado"
      className="flex scroll-mt-28 cursor-crosshair touch-pan-y flex-col gap-1.5 select-none" {...eventos}>
      {children}
    </div>
  );
}

/** Valor de um canal num ponto, com a unidade. */
function ler(c: Canais, id: "v" | "ac" | "tr" | "mu" | "vo", i: number, t: T): string {
  const v = c[id]?.[i] ?? null;
  if (v === null) return "—";
  if (id === "mu") return v === 0 ? t.neutro : v < 0 ? t.marchaAtras : String(v);
  return String(v).replace("-", "−");
}
const UNIDADE = { dif: "s", v: "km/h", ac: "%", tr: "%", mu: "", vo: "%" };

/** Nome do canal à esquerda, valores das duas voltas à direita (no sítio do cursor). */
function CabecaCanal({ c, par, dif, cursor, t, sep }: { c: Canal; par: Par; dif: Serie | null; cursor: Cursor; t: T; sep: Sep }) {
  const d = useCursor(cursor);
  const i = indiceEm(d, par.passo, par.canaisA.v.length);
  const ms = c.id === "dif" && dif ? valorEm(dif, par.passo, d) : null;
  return (
    <div aria-hidden className="ml-9 flex items-baseline justify-between gap-2 text-sm leading-5">
      <span className="truncate text-texto-2">{t[c.id]}{UNIDADE[c.id] && <span className="hidden text-texto-3 @xs:inline"> ({UNIDADE[c.id]})</span>}</span>
      {c.id === "dif" ? (
        <span className="flex items-center gap-1.5 font-titulo text-base font-semibold whitespace-nowrap tabular-nums">
          {ms === null ? "—" : <><Marca ms={ms} />{deltaMs(ms, sep)} {palavra(ms, t)}</>}
        </span>
      ) : (
        <span className="flex shrink-0 items-baseline gap-2.5 font-titulo text-base font-semibold tabular-nums @2xl:gap-4">
          <span className="flex items-center gap-1.5"><Traco /><span className="min-w-7 text-right">{ler(par.canaisA, c.id, i, t)}</span></span>
          {par.canaisB && <span className="flex items-center gap-1.5 text-texto-2"><Traco b /><span className="min-w-7 text-right">{ler(par.canaisB, c.id, i, t)}</span></span>}
        </span>
      )}
    </div>
  );
}

/** Os traços de um canal. Só voltam a desenhar-se ao mudar de voltas ou de janela. */
function Tracos({ c, par, dif, j }: { c: Canal; par: Par; dif: Serie | null; j: Janela }) {
  const { passo, canaisA: A, canaisB: B, curvas } = par;
  const d = useMemo(() => {
    const L = (s: Serie | null | undefined) => (s ? linha(s, passo, c.min, c.max, j, c.id === "mu") : "");
    if (c.id === "dif") {
      const s = dif ?? [];
      return {
        a: L(s), b: "",
        perde: area(s.map((v) => (v === null ? null : Math.max(v, 0))), passo, c.min, c.max, 0, j),
        ganha: area(s.map((v) => (v === null ? null : Math.min(v, 0))), passo, c.min, c.max, 0, j),
      };
    }
    const cheio = c.id === "ac" || c.id === "tr" ? area(A[c.id], passo, c.min, c.max, 0, j) : "";
    return { a: L(A[c.id]), b: L(B?.[c.id]), ...(c.id === "ac" ? { ganha: cheio } : c.id === "tr" ? { perde: cheio } : {}) };
  }, [c, passo, A, B, dif, j]);
  const traco = { fill: "none", vectorEffect: "non-scaling-stroke", strokeLinejoin: "round" } as const;
  return (
    <svg aria-hidden viewBox={`${j.de} 0 ${j.ate - j.de} 100`} preserveAspectRatio="none" className="absolute inset-0 h-full w-full overflow-hidden">
      {curvas.map((k) => <rect key={k.curva} x={k.w0} width={k.w1 - k.w0} y={0} height={100} fill="var(--superficie-2)" />)}
      {curvas.map((k) => <line key={k.curva} x1={k.apice} x2={k.apice} y1={0} y2={100} stroke="var(--linha)" {...traco} />)}
      {c.grelha.map((g) => (
        <line key={g.v} x1={j.de} x2={j.ate} y1={topo(g.v, c)} y2={topo(g.v, c)} stroke={g.v === 0 ? "var(--linha-forte)" : "var(--linha)"} {...traco} />
      ))}
      {d.perde && <path d={d.perde} fill="var(--vermelho-dado)" fillOpacity={0.35} />}
      {d.ganha && <path d={d.ganha} fill="var(--verde)" fillOpacity={0.3} />}
      {/* A de comparação por baixo: onde as duas são iguais vê-se uma linha só. */}
      {d.b && <path d={d.b} stroke="var(--cobre)" strokeWidth={2} strokeDasharray="6 3" {...traco} />}
      <path d={d.a} stroke="var(--texto)" strokeWidth={2} {...traco} />
    </svg>
  );
}

function LinhaCursor({ cursor, j }: { cursor: Cursor; j: Janela }) {
  const x = pct(useCursor(cursor), j);
  return x < 0 || x > 100 ? null : <span aria-hidden className="absolute inset-y-0 w-px bg-texto" style={{ left: `${x}%` }} />;
}

/** Os números das curvas por cima dos gráficos, em duas linhas para não se atropelarem: as
 *  medidas primeiro, e das que só o mapa tem as que ainda couberem. */
function NumerosCurvas({ curvas, j, area: ref }: { curvas: CurvaAvancada[]; j: Janela; area: Ref<HTMLDivElement> }) {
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
