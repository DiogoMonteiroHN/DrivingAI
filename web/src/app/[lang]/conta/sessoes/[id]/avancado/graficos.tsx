"use client";

import { useEffect, useMemo, useRef, type ReactNode } from "react";
import {
  area, difCurta, difDesde, escalaDif, indiceEm, janelaDoTroco, linha, nomeDaCurva, valorEm,
  type Canais, type CurvaAvancada, type Janela, type MapaAvancado, type Par, type Serie, type TextosAvancado,
} from "@/lib/avancado-grafico";
import { deltaMs, type Sep } from "@/lib/tempos";
import { type Cursor, useCursor } from "./cursor";
import { Barra, Deslizador, EixoMetros, fundoDif, LinhaCursor, Marca, type Metros, NumerosCurvas, onde, palavra, type Palco_, Selecao, topo, usePalco } from "./palco";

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

type Canal = {
  id: "dif" | "v" | "ac" | "tr" | "mu" | "vo";
  altura: string;
  min: number; max: number;
  /** Linhas da grelha, com o texto que fica à esquerda. */
  grelha: { v: number; texto: string }[];
};

/** Os gráficos de duas voltas por distância na pista, uns por baixo dos outros, com um só cursor.
 *  Ampliar muda só a janela do desenho; nada se anima. */
export function Graficos({ par, mapa, cursor, janela, mudarJanela, t, sep, metros }: {
  par: Par; mapa: MapaAvancado | null; cursor: Cursor; janela: Janela | null; mudarJanela: (j: Janela | null) => void;
  t: T; sep: Sep; metros: Metros;
}) {
  const { passo, comprimentoM, curvas, canaisA: A, canaisB: B } = par;
  const p = usePalco({ passo, comprimentoM, curvas, cursor, janela, mudarJanela });
  const { j } = p;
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

  return (
    <div className="flex min-w-0 flex-col gap-3">
      <Fichas curvas={curvas} janela={janela} t={t} sep={sep} total={par.b ? par.totalMs : null} mudar={(c) => {
        if (c) p.mover(c.apice);
        mudarJanela(c && janelaDoTroco(c, comprimentoM));
      }} atual={centrada ?? null} />
      <Barra p={p} mapa={mapa} comprimentoM={comprimentoM} curvas={curvas} janela={janela} cursor={cursor} dif={dif} passo={passo} t={t} sep={sep} metros={metros} />
      <Palco cursor={cursor} par={par} dif={dif} t={t} sep={sep} metros={metros} ampliado={!!janela} {...p.eventos}>
        <NumerosCurvas curvas={curvas} j={j} area={p.area} />
        {canais.map((c) => (
          <div key={c.id}>
            <CabecaCanal c={c} par={par} dif={dif} cursor={cursor} t={t} sep={sep} />
            <div className={`relative ml-9 border-y border-linha ${c.altura}`}>
              {c.grelha.map((g) => (
                <span key={g.v} aria-hidden className="absolute right-full mr-1.5 -translate-y-1/2 text-xs leading-none text-texto-3 tabular-nums"
                  style={{ top: `${topo(g.v, c)}%` }}>{g.texto}</span>
              ))}
              <Tracos c={c} par={par} dif={dif} j={j} />
              <Selecao p={p} />
              <LinhaCursor cursor={cursor} j={j} />
            </div>
          </div>
        ))}
        <EixoMetros j={j} metros={metros} meta={t.meta} />
      </Palco>
    </div>
  );
}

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

/** O conjunto dos gráficos: quem usa o teclado ou um leitor de ecrã ouve o sítio e os valores das
 *  duas voltas. */
function Palco({ cursor, par, dif, t, sep, metros, ampliado, children, ...eventos }: {
  cursor: Cursor; par: Par; dif: Serie | null; t: T; sep: Sep; metros: Metros; ampliado: boolean; children: ReactNode;
} & Palco_["eventos"]) {
  const texto = (d: number) => {
    const i = indiceEm(d, par.passo, par.canaisA.v.length);
    const ms = dif && valorEm(dif, par.passo, d);
    // Volta a volta, com o nome: "Volta 4: Velocidade 212 km/h, Acelerador 100 %…".
    const lido = ([[par.a.nome, par.canaisA], [par.b?.nome, par.canaisB]] as const).flatMap(([nome, c]) => (c ? [
      `${nome}: ${(["v", "ac", "tr", "mu", "vo"] as const).filter((id) => c[id]).map((id) => `${t[id]} ${ler(c, id, i, t)} ${UNIDADE[id]}`.trim()).join(", ")}`,
    ] : []));
    return [`${onde(par.curvas, d, t)}, ${metros(d)}`, ...(ms === null ? [] : [`${deltaMs(ms, sep)} s, ${palavra(ms, t)}${ampliado ? ` ${t.desdeAqui}` : ""}`]), ...lido].join("; ");
  };
  return (
    <Deslizador cursor={cursor} comprimentoM={par.comprimentoM} rotulo={t.posicao} texto={texto} descricao="avancado-teclado" {...eventos}>
      {children}
    </Deslizador>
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
