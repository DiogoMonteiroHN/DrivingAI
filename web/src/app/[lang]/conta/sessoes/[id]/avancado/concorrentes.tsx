"use client";

import { Fragment, useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { ChevronDown } from "lucide-react";
import { expandirPar, IGUAL_RIVAL_M, type MapaAvancado, type Par, type RespostaPar } from "@/lib/avancado-grafico";
import { distanciaAoLider, escala, linhasDoQuadro, ritmoLadoALado, type LinhaQuadro, type RespostaExtras, type VoltaCarro } from "@/lib/extras-ecra";
import type { RivalExtras } from "@/lib/extras-formato";
import { deltaMs, segundosSemSinal, tempoVolta, type Sep } from "@/lib/tempos";
import { Cartao } from "../../../../_painel/blocos";
import { DuasVoltas, mostrarTroco } from "./duas-voltas";
import { Engenheiro } from "./engenheiro";
import { Tentar } from "./esqueleto";
import { Traco } from "./graficos";
import { useVolta } from "./leitor";
import { Marca } from "./palco";
import { pedir, textoFalha } from "./pedidos";
import type { PropsExtra } from "./separadores";

type T = RespostaExtras["textos"]["concorrentes"];
type ParVisto = { pedido: string; par: Par; mapa: MapaAvancado | null };
/** "Carro 7" (ou "Tu") e a equipa, se se souber. */
type Partes = [string, string | undefined];
type Falhou = { pedido: string; falha: string };
const caixa = "min-h-11 w-full rounded-lg border border-linha-forte bg-superficie px-3 text-base";

/** Os outros carros da sessão: o quadro, o ritmo volta a volta e o traçado de um rival contra o do
 *  piloto. Um carro é sempre "Carro N" e a equipa. */
export default function Concorrentes(props: PropsExtra) {
  const { extras, base, sep } = props;
  const t = extras.textos.concorrentes;
  const { quadro } = extras;
  const linhas = useMemo(() => (quadro ? linhasDoQuadro(quadro.carros) : []), [quadro]);
  const partes = (carro: number): Partes => {
    const l = linhas.find((x) => x.carro === carro);
    return [l?.eu ? t.tu : t.n.replace("{n}", String(carro + 1)), l?.equipa == null ? undefined : extras.equipas[String(l.equipa)]];
  };
  const nome = (carro: number) => partes(carro).filter(Boolean).join(" · ");
  // Só se os dados dos outros carros foram desligados entretanto.
  if (!quadro) return <Cartao><p>{base.textos.separadores.falhou}</p></Cartao>;
  const eu = linhas.find((l) => l.eu);
  return (
    <>
      <Cartao titulo={t.quadro.titulo} idTitulo="avancado-quadro">
        {!quadro.final && <p className="text-sm text-texto-3">{t.quadro.provisorio}</p>}
        <Quadro linhas={linhas} quadro={quadro} compostos={extras.compostos} t={t} sep={sep} partes={partes} melhor={base.textos.comparar.melhor} />
        <p className="max-w-prose text-sm text-texto-3">{t.quadro.nota}</p>
      </Cartao>
      {eu && linhas.length > 1 && <Ritmo eu={eu} linhas={linhas} compostos={extras.compostos} t={t} sep={sep} nome={nome} />}
      <ContraRival {...props} nome={nome} />
    </>
  );
}

const ou = (v: number | null | undefined, f: (x: number) => string = String) => (v == null ? "—" : f(v));

/** Uma linha por carro. No telemóvel ficam a posição, o carro e a melhor volta; o resto abre por baixo. */
function Quadro({ linhas, quadro, compostos, t, sep, partes, melhor }: {
  linhas: LinhaQuadro[]; quadro: NonNullable<RespostaExtras["quadro"]>; compostos: Record<string, string>; t: T; sep: Sep; partes: (carro: number) => Partes; melhor: string;
}) {
  const [aberto, setAberto] = useState<number | null>(null);
  const q = t.quadro;
  const distancias = useMemo(() => (quadro.corrida ? distanciaAoLider(quadro.carros, quadro.final) : null), [quadro]);
  const minimo = (f: (l: LinhaQuadro) => number | null | undefined) => Math.min(...linhas.map((l) => f(l) ?? Infinity));
  const topo = { volta: minimo((l) => l.melhor?.ms), setores: [0, 1, 2].map((k) => minimo((l) => l.setores[k])) };
  /** O melhor de todos leva a marca roxa, como nos ecrãs de cronometragem. */
  const comMarca = (texto: string, sim: boolean) => (sim ? (
    <span className="inline-flex items-center gap-1.5 font-bold"><span aria-hidden className="size-2.5 shrink-0 bg-roxo" />{texto}<span className="sr-only"> ({melhor})</span></span>
  ) : texto);
  const segundos = (ms: number) => segundosSemSinal(ms, sep);
  const colunas: [string, (l: LinhaQuadro) => ReactNode][] = [
    ...(linhas.some((l) => l.setores.some((x) => x !== null)) ? [0, 1, 2].map((k): [string, (l: LinhaQuadro) => ReactNode] =>
      [q.setor.replace("{n}", String(k + 1)), (l) => comMarca(ou(l.setores[k], segundos), l.setores[k] !== null && l.setores[k] === topo.setores[k])]) : []),
    [q.ritmo, (l) => ou(l.ritmo?.ms, (ms) => tempoVolta(ms, sep))],
    [q.pneus, (l) => (l.pneus.length ? l.pneus.map((p, i) => <span key={i} className="block whitespace-nowrap">{compostos[String(p.comp)] ?? "—"} {p.voltas}</span>) : "—")],
    ...(quadro.corrida ? [
      [q.paragens, (l) => ou(l.paragens)],
      [q.distancia, (l) => {
        const d = distancias?.get(l.carro);
        return !d ? (l.pos === 1 && distancias?.size ? q.lider : "—") : "ms" in d ? deltaMs(d.ms, sep) : d.voltas === 1 ? q.umaVolta : q.voltas.replace("{n}", String(d.voltas));
      }],
    ] as [string, (l: LinhaQuadro) => ReactNode][] : []),
    ...(linhas.some((l) => l.penS) ? [[q.penalizacoes, (l) => ou(l.penS, (x) => `${x} s`)] as [string, (l: LinhaQuadro) => ReactNode]] : []),
  ];
  const celula = "hidden px-1.5 py-2 text-right text-sm leading-snug @4xl:table-cell @5xl:px-2 @5xl:text-base";
  return (
    <div className="relative overflow-x-auto" tabIndex={0} role="group" aria-labelledby="avancado-quadro">
      <table className="w-full text-left tabular-nums">
        <thead>
          <tr className="border-b border-linha-forte text-sm text-texto-3">
            <th scope="col" className="py-2 pr-2">{q.pos}</th>
            <th scope="col" className="p-2">{q.carro}</th>
            <th scope="col" className="p-2 text-right">{q.melhor}</th>
            {colunas.map(([x]) => <th key={x} scope="col" className={`${celula} @5xl:text-sm`}>{x}</th>)}
            <th scope="col" className="w-11 @4xl:hidden"><span className="sr-only">{q.titulo}</span></th>
          </tr>
        </thead>
        <tbody>
          {linhas.map((l) => {
            const estado = l.estado === null ? undefined : (q.estados as Record<string, string>)[String(l.estado)];
            const css = l.eu ? "bg-superficie-2 font-semibold" : "";
            const [quem, equipa] = partes(l.carro);
            return (
              <Fragment key={l.carro}>
                <tr className={`border-b border-linha ${css}`}>
                  <td className="py-2 pr-2 pl-1 font-titulo text-xl font-bold">{ou(l.pos)}</td>
                  <th scope="row" className={`p-2 leading-snug ${l.eu ? "font-semibold" : "font-normal"}`}>
                    <span className="whitespace-nowrap">{quem}</span>
                    {equipa && <span className="block text-sm font-normal text-texto-2">{equipa}</span>}
                    {estado && <span className="block text-sm font-semibold text-texto-2">{estado}</span>}
                  </th>
                  <td className="p-2 text-right whitespace-nowrap">{comMarca(ou(l.melhor?.ms, (ms) => tempoVolta(ms, sep)), !!l.melhor && l.melhor.ms === topo.volta)}</td>
                  {colunas.map(([x, f]) => <td key={x} className={celula}>{f(l)}</td>)}
                  <td className="text-right @4xl:hidden">
                    <button type="button" aria-expanded={aberto === l.carro} aria-label={q.mais.replace("{nome}", () => quem)}
                      onClick={() => setAberto(aberto === l.carro ? null : l.carro)}
                      className="inline-grid size-11 cursor-pointer place-items-center rounded-lg text-texto-2 hover:bg-superficie-2">
                      <ChevronDown aria-hidden size={20} strokeWidth={1.75} className={aberto === l.carro ? "rotate-180" : ""} />
                    </button>
                  </td>
                </tr>
                {aberto === l.carro && (
                  <tr className="border-b border-linha @4xl:hidden">
                    <td colSpan={4} className="pb-3">
                      <dl className="grid grid-cols-[auto_1fr] gap-x-5 gap-y-1 rounded-lg bg-superficie-2 p-3 text-sm">
                        {colunas.map(([x, f]) => (
                          <div key={x} className="contents"><dt className="text-texto-2">{x}</dt><dd className="text-right font-semibold">{f(l)}</dd></div>
                        ))}
                      </dl>
                    </td>
                  </tr>
                )}
              </Fragment>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

/** O tempo de cada volta contra o de outro carro, com o valor da volta escolhida por cima e a tabela. */
function Ritmo({ eu, linhas, compostos, t, sep, nome }: {
  eu: LinhaQuadro; linhas: LinhaQuadro[]; compostos: Record<string, string>; t: T; sep: Sep; nome: (carro: number) => string;
}) {
  const outros = linhas.filter((l) => !l.eu && l.voltas.length > 0);
  // Abre no carro logo à frente ou, em primeiro, no de trás.
  const [escolhido, setEscolhido] = useState(() => (
    (eu.pos !== null && (outros.find((l) => l.pos === (eu.pos as number) - 1) ?? outros.find((l) => l.pos === (eu.pos as number) + 1))) || outros[0])?.carro ?? null);
  const outro = outros.find((l) => l.carro === escolhido);
  const r = useMemo(() => (outro ? ritmoLadoALado(eu.voltas, outro.voltas) : null), [eu, outro]);
  const [vista, setVista] = useState<number | null>(null);
  if (!outro || !r) return null;
  const { voltas } = r;
  const n = voltas.length;
  const atual = voltas[Math.min(vista ?? n - 1, n - 1)];
  const e = escala(r.min, r.max);
  const y = (ms: number) => (1 - (ms - e.min) / (e.max - e.min)) * 100;
  const x = (volta: number) => ((volta - 0.5) / n) * 100;
  const traco = (de: (v: (typeof voltas)[number]) => VoltaCarro | null) => voltas.reduce((d, v, i) => {
    const ms = de(v)?.ms;
    return ms == null ? d : `${d}${i > 0 && de(voltas[i - 1])?.ms != null ? "L" : "M"}${x(v.n)},${y(ms)}`;
  }, "");
  const eTraco = { fill: "none", vectorEffect: "non-scaling-stroke", strokeLinejoin: "round" } as const;
  const pontos = (de: (v: (typeof voltas)[number]) => VoltaCarro | null, css: string) => n <= 40 && voltas.map((v) => {
    const ms = de(v)?.ms;
    return ms != null && ms <= e.max && (
      <span key={v.n} aria-hidden className={`absolute size-2 -translate-1/2 rounded-full ring-2 ring-superficie ${css}`} style={{ left: `${x(v.n)}%`, top: `${y(ms)}%` }} />
    );
  });
  const notas = (v: VoltaCarro | null) => v && [v.comp !== null && compostos[String(v.comp)], v.boxes && t.ritmo.boxes, !v.valida && t.ritmo.anulada].filter(Boolean).join(" · ");
  const tempo = (v: VoltaCarro | null) => tempoVolta(v?.ms, sep);
  const aoMexer = (ev: PointerEvent<HTMLDivElement>) => {
    const c = ev.currentTarget.getBoundingClientRect();
    setVista(Math.min(Math.max(Math.floor(((ev.clientX - c.left) / c.width) * n), 0), n - 1));
  };
  const aoTeclar = (ev: KeyboardEvent) => {
    const i = atual.n - 1;
    const alvo = { ArrowRight: i + 1, ArrowUp: i + 1, ArrowLeft: i - 1, ArrowDown: i - 1, Home: 0, End: n - 1 }[ev.key];
    if (alvo === undefined || ev.ctrlKey || ev.metaKey || ev.altKey) return;
    ev.preventDefault();
    setVista(Math.min(Math.max(alvo, 0), n - 1));
  };
  const marcasX = voltas.filter((v) => n <= 10 || v.n === 1 || v.n % (n > 40 ? 10 : 5) === 0);
  const diferenca = atual.difMs === null ? "—" : `${deltaMs(atual.difMs, sep)} s`;
  const nVolta = `${t.ritmo.volta} ${atual.n}`;
  return (
    <Cartao titulo={t.ritmo.titulo} idTitulo="avancado-ritmo">
      <label className="flex max-w-md flex-col gap-1 text-sm text-texto-2">
        {t.ritmo.com}
        <select className={caixa} value={outro.carro} onChange={(ev) => setEscolhido(Number(ev.target.value))}>
          {outros.map((l) => <option key={l.carro} value={l.carro}>{l.pos !== null ? `${l.pos}. ` : ""}{nome(l.carro)}</option>)}
        </select>
      </label>
      <div className="grid grid-cols-2 gap-x-6 gap-y-1 @2xl:flex @2xl:flex-wrap @2xl:items-baseline @2xl:gap-x-8">
        <p className="font-titulo text-xl font-bold tabular-nums">{nVolta}</p>
        <p className="flex items-center gap-2 font-titulo text-xl font-bold whitespace-nowrap tabular-nums @2xl:order-last">
          {atual.difMs !== null && <Marca ms={atual.difMs} />}{diferenca}
        </p>
        {([[eu, atual.a, false], [outro, atual.b, true]] as const).map(([l, v, b]) => (
          <p key={l.carro} className="flex min-w-0 flex-col leading-tight @2xl:w-44">
            <span className="flex items-center gap-2 text-sm text-texto-2"><Traco b={b} /><span className="truncate">{nome(l.carro)}</span></span>
            <span className="font-titulo text-lg font-semibold tabular-nums">{tempo(v)}</span>
            <span className="min-h-4 text-xs text-texto-3">{notas(v)}</span>
          </p>
        ))}
      </div>
      <div className="pt-2 pb-1">
        <div role="slider" tabIndex={0} aria-label={t.ritmo.grafico} aria-valuemin={1} aria-valuemax={n} aria-valuenow={atual.n}
          aria-valuetext={`${nVolta}; ${nome(eu.carro)} ${tempo(atual.a)}; ${nome(outro.carro)} ${tempo(atual.b)}; ${t.ritmo.diferenca} ${diferenca}`}
          onPointerMove={aoMexer} onPointerDown={aoMexer} onKeyDown={aoTeclar} className="relative ml-14 h-48 cursor-crosshair touch-pan-y border-y border-linha select-none @4xl:h-56">
          {e.grelha.map((g) => (
            <span key={g} aria-hidden className="absolute right-full mr-1.5 -translate-y-1/2 text-xs leading-none text-texto-3 tabular-nums" style={{ top: `${y(g)}%` }}>{tempoVolta(g, sep)}</span>
          ))}
          <svg aria-hidden viewBox="0 0 100 100" preserveAspectRatio="none" className="absolute inset-0 h-full w-full overflow-hidden">
            {e.grelha.map((g) => <line key={g} x1={0} x2={100} y1={y(g)} y2={y(g)} stroke="var(--linha)" {...eTraco} />)}
            <path d={traco((v) => v.b)} stroke="var(--cobre)" strokeWidth={2} strokeDasharray="6 3" {...eTraco} />
            <path d={traco((v) => v.a)} stroke="var(--texto)" strokeWidth={2} {...eTraco} />
          </svg>
          {pontos((v) => v.b, "bg-cobre")}
          {pontos((v) => v.a, "bg-texto")}
          <span aria-hidden className="absolute inset-y-0 w-px bg-texto" style={{ left: `${x(atual.n)}%` }} />
        </div>
        <div aria-hidden className="relative ml-14 h-5 text-xs text-texto-3 tabular-nums">
          {marcasX.map((v) => <span key={v.n} className="absolute top-1 -translate-x-1/2" style={{ left: `${x(v.n)}%` }}>{v.n}</span>)}
        </div>
        <p aria-hidden className="ml-14 text-xs text-texto-3">{t.ritmo.volta}</p>
      </div>
      <p className="max-w-prose text-sm text-texto-3">{t.ritmo.mais}</p>
      <details>
        <summary className="flex min-h-11 cursor-pointer items-center text-sm font-semibold underline">{t.ritmo.tabela}</summary>
        <table className="w-full text-left tabular-nums @4xl:max-w-3xl">
          <caption className="sr-only">{t.ritmo.titulo}</caption>
          <thead>
            <tr className="border-b border-linha-forte text-sm text-texto-3">
              <th scope="col" className="py-2 pr-2">{t.ritmo.volta}</th>
              <th scope="col" className="p-2 text-right">{nome(eu.carro)}</th>
              <th scope="col" className="p-2 text-right">{nome(outro.carro)}</th>
              <th scope="col" className="py-2 pl-2 text-right">{t.ritmo.diferenca} (s)</th>
            </tr>
          </thead>
          <tbody>
            {voltas.map((v) => (
              <tr key={v.n} className="border-b border-linha align-top">
                <th scope="row" className="py-2 pr-2 font-normal">{v.n}</th>
                {[v.a, v.b].map((l, i) => (
                  <td key={i} className="p-2 text-right">{tempo(l)}<span className="block text-xs text-texto-3">{notas(l)}</span></td>
                ))}
                <td className="py-2 pl-2 text-right whitespace-nowrap">
                  {v.difMs === null ? "—" : <span className="inline-flex items-center gap-1.5"><Marca ms={v.difMs} />{deltaMs(v.difMs, sep)}</span>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </Cartao>
  );
}

const PAPEIS = [["daFrente", "frente"], ["deTras", "tras"], ["lider", "lider"], ["maisRapida", "rapida"]] as const;
const chaveDe = (r: RivalExtras) => `${r.carro}-${r.volta}`;
/** Primeiro quem o piloto quer passar, depois quem o quer passar, o líder e a volta mais rápida. */
const ordem = (r: RivalExtras) => PAPEIS.findIndex(([k]) => r[k]);

/** O traçado de um rival contra o do piloto, com os mesmos gráficos da pilotagem. */
function ContraRival({ extras, leitor, modo, base, url, sep, metros, escolhida, cursor, janela, mudarJanela, escolherVolta, nome }: PropsExtra & { nome: (carro: number) => string }) {
  const t = extras.textos.concorrentes.pista;
  const numero = base.voltas.find((v) => v.id === escolhida)?.n ?? 0;
  const { ficheiro, tentar } = useVolta(leitor, extras.ficheiros.includes(numero) ? escolhida : null);
  const [escolhido, setEscolhido] = useState<string | null>(null);
  const [vindo, setVindo] = useState<ParVisto | Falhou | null>(null);
  const [tentativa, setTentativa] = useState(0);
  const cache = useRef(new Map<string, ParVisto>());
  const sitio = useRef<HTMLDivElement>(null);
  const rivais = useMemo(() => (ficheiro && ficheiro !== "falhou" ? [...ficheiro.rivais].sort((a, b) => ordem(a) - ordem(b)) : []), [ficheiro]);
  // Ao mudar de volta fica o mesmo carro, se também lá estiver.
  const rival = rivais.find((r) => chaveDe(r) === escolhido) ?? rivais.find((r) => String(r.carro) === escolhido?.split("-")[0]) ?? rivais[0];
  const pedido = rival ? `${url}?a=${escolhida}&b=r:${chaveDe(rival)}` : null;
  useEffect(() => {
    if (!pedido) return;
    const c = new AbortController();
    const feito = cache.current.get(pedido);
    void (feito ? Promise.resolve<ParVisto | Falhou>(feito) : pedir<RespostaPar>(pedido, c.signal).then((r): ParVisto | Falhou => (
      "falha" in r ? { pedido, falha: r.falha } : r.dados.par ? { pedido, par: expandirPar(r.dados.par), mapa: r.dados.mapa } : { pedido, falha: "falhou" }
    ))).then((v) => {
      if (c.signal.aborted) return;
      if ("par" in v) cache.current.set(pedido, v);
      setVindo(v);
    });
    return () => c.abort();
  }, [pedido, tentativa]);

  const feito = vindo && "par" in vindo && pedido ? vindo : null;
  const falha = vindo && "falha" in vindo && vindo.pedido === pedido ? vindo.falha : null;
  const aCarregar = ficheiro === undefined || (!!pedido && vindo?.pedido !== pedido);
  const erro = (texto: string, outraVez: () => void) => (
    <div role="alert" className="flex flex-col items-start gap-2"><p>{texto}</p><Tentar t={modo} onClick={outraVez} /></div>
  );
  return (
    <>
      <Cartao titulo={t.titulo} idTitulo="avancado-rival">
        <div className="grid grid-cols-1 gap-3 @2xl:grid-cols-2">
          {escolherVolta(base.textos.comparar.volta)}
          {rival && (
            <label className="flex flex-col gap-1 text-sm text-texto-2">
              {t.rival}
              <select className={caixa} value={chaveDe(rival)} onChange={(e) => setEscolhido(e.target.value)}>
                {rivais.map((r) => (
                  <option key={chaveDe(r)} value={chaveDe(r)}>
                    {[
                      `${nome(r.carro)}: ${PAPEIS.filter(([k]) => r[k]).map(([, p]) => t.papeis[p]).join(", ")}`,
                      r.volta !== numero && t.voltaDele.replace("{n}", String(r.volta)), r.tempoMs && tempoVolta(r.tempoMs, sep),
                    ].filter(Boolean).join(" · ")}
                  </option>
                ))}
              </select>
            </label>
          )}
        </div>
        {ficheiro === "falhou" && erro(base.textos.separadores.falhou, tentar)}
        {(ficheiro === null || (ficheiro && ficheiro !== "falhou" && !rival)) && <p>{t.sem}</p>}
        {falha && erro(falha in base.textos.comparar ? (base.textos.comparar as unknown as Record<string, string>)[falha] : textoFalha(falha, modo), () => { setVindo(null); setTentativa((n) => n + 1); })}
        {aCarregar && !feito && <p role="status" className="text-texto-2">{base.textos.separadores.aCarregar}</p>}
      </Cartao>
      {feito && !falha && (
        <>
          <Engenheiro par={feito.par} semPar="" t={base.textos} aCarregar={aCarregar} sep={sep} mostrar={(j, d) => mostrarTroco(sitio, cursor, mudarJanela, j, d)} />
          <DuasVoltas par={feito.par} mapa={feito.mapa} cursor={cursor} janela={janela} mudarJanela={mudarJanela} t={base.textos} sep={sep} metros={metros}
            aCarregar={aCarregar} osm={base.osm} sitio={sitio} igualM={IGUAL_RIVAL_M} nota={t.nota} />
        </>
      )}
    </>
  );
}
