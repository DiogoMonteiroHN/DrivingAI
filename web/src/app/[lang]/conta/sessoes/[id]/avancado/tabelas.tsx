"use client";

import { Fragment, useState, type ReactNode } from "react";
import { ChevronDown, LineChart } from "lucide-react";
import { type Arranque, type CurvaAvancada, IGUAL_MS, type LadoCurva, nomeDaCurva, type NumerosVolta, type Par, type TextosAvancado } from "@/lib/avancado-grafico";
import { deltaMs, segundosSemSinal, tempoVolta, type Sep } from "@/lib/tempos";
import { Traco } from "./graficos";
import { Marca } from "./palco";

type Comum = { sep: Sep };
const valor = (v: number | null, f: (x: number) => string = String) => (v === null ? "—" : f(v));

/** Diferença com sinal e uma marca de cor; o leitor de ecrã diz a palavra. */
function Diferenca({ ms, sep, t }: { ms: number | null; sep: Sep; t: TextosAvancado["curvas"] }) {
  if (ms === null) return <>—</>;
  const igual = Math.abs(ms) < IGUAL_MS;
  return (
    <span className="inline-flex items-center gap-2 font-semibold whitespace-nowrap text-texto">
      <Marca ms={ms} />
      {igual ? `±${segundosSemSinal(ms, sep)}` : deltaMs(ms, sep)}
      <span className="sr-only"> ({igual ? t.igual : ms > 0 ? t.perdes : t.ganhas})</span>
    </span>
  );
}

/** As medidas de cada curva nas duas voltas, ordenáveis pela perda. No telemóvel ficam a curva e
 *  a diferença; o resto abre por baixo. `oficiais`: os números são os do circuito. `igualM`: abaixo
 *  destes metros, travagem e acelerador contam como iguais (contra um rival, a medida não dá mais). */
export function CurvasDetalhe({ par, oficiais, t, sep, ver, igualM = 0, nota }: {
  par: Par; oficiais: boolean; t: TextosAvancado["curvas"]; ver: (c: CurvaAvancada) => void; igualM?: number; nota?: string;
} & Comum) {
  const [ordem, setOrdem] = useState<"perda" | "pista">("perda");
  const [aberta, setAberta] = useState<number | null>(null);
  const comB = !!par.b;
  if (par.curvas.length === 0) return <p>{t.nenhuma}</p>;
  const curvas = ordem === "perda" && comB
    ? [...par.curvas].sort((a, b) => (b.difMs ?? -Infinity) - (a.difMs ?? -Infinity)) : par.curvas;
  const perto = (x: number | null, y: number | null | undefined) => x !== null && y != null && Math.abs(x - y) < igualM;
  const colunas: [string, (l: LadoCurva, a?: LadoCurva) => string][] = [
    [`${t.travagem} (m)`, (l, a) => (l.pedal === a?.pedal && perto(l.travagemM, a?.travagemM) ? t.igual
      : l.pedal === "levanta" ? t.levanta.replace("{m}", l.travagemM === null ? "" : String(l.travagemM)).trim() : valor(l.travagemM))],
    [`${t.semFundo} (m)`, (l, a) => (perto(l.semFundoM, a?.semFundoM) ? t.igual : valor(l.semFundoM))],
    [`${t.entrada} (km/h)`, (l) => valor(l.entradaKmh)],
    [`${t.vmin} (km/h)`, (l) => valor(l.vminKmh)],
    [`${t.saida} (km/h)`, (l) => valor(l.saidaKmh)],
    [`${t.aceleracao} (m)`, (l, a) => (l.pedal === "fundo" ? t.sempre : perto(l.aceleracaoM, a?.aceleracaoM) ? t.igual : valor(l.aceleracaoM))],
    [t.mudanca, (l) => valor(l.mudanca)],
    [`${t.tempo} (s)`, (l) => valor(l.ms, (x) => segundosSemSinal(x, sep))],
  ];
  // No telemóvel, sem comparação, fica à vista a velocidade mínima em vez da diferença.
  const largo = (nome: string) => (!comB && nome.startsWith(t.vmin) ? "" : "hidden @4xl:table-cell");
  const daVolta = (nome: string | undefined) => <span className="sr-only">{nome}: </span>;
  // O que falta às curvas para dar a volta toda: só com tempos oficiais e todas as curvas medidas.
  const todas = comB && par.totalMs !== null && par.curvas.every((c) => c.difMs !== null);
  const entre = todas ? (par.totalMs as number) - par.curvas.reduce((x, c) => x + (c.difMs as number), 0) : null;
  const juntas = par.curvas.some((c) => c.com.length > 0);
  const botao = "min-h-11 cursor-pointer rounded-lg border px-4 text-sm";
  return (
    <>
      {comB && (
        <div role="group" aria-label={t.ordem} className="flex flex-wrap items-center gap-2">
          {(["perda", "pista"] as const).map((o) => (
            <button key={o} type="button" aria-pressed={ordem === o} onClick={() => setOrdem(o)}
              className={`${botao} ${ordem === o ? "border-texto bg-superficie-2 font-semibold" : "border-linha text-texto-2 hover:border-linha-forte"}`}>{t[o]}</button>
          ))}
          <span className="ml-auto"><Legenda par={par} /></span>
        </div>
      )}
      <div className="relative overflow-x-auto" tabIndex={0} role="group" aria-labelledby="avancado-curvas">
        <table className="w-full text-left tabular-nums">
          <caption className="sr-only">{t.titulo}</caption>
          <thead>
            <tr className="border-b border-linha-forte text-sm text-texto-3">
              <th scope="col" className="py-2 pr-2">{t.curva}</th>
              {comB && <th scope="col" className="p-2 text-right">{t.diferenca} (s)</th>}
              {colunas.map(([nome]) => <th key={nome} scope="col" className={`p-2 text-right ${largo(nome)}`}>{nome}</th>)}
              <th scope="col" className="w-11 @4xl:hidden"><span className="sr-only">{t.titulo}</span></th>
            </tr>
          </thead>
          <tbody>
            {curvas.map((c) => (
              <Fragment key={c.curva}>
                <tr className="border-b border-linha">
                  <th scope="row" className="py-1 pr-2 font-normal">
                    <button type="button" onClick={() => ver(c)} title={t.ver.replace("{n}", nomeDaCurva(c))} aria-label={t.ver.replace("{n}", nomeDaCurva(c))}
                      className="inline-flex min-h-11 min-w-16 cursor-pointer items-center gap-2 rounded-lg px-2 hover:bg-superficie-2">
                      <span className="font-titulo text-xl font-bold">{nomeDaCurva(c)}</span>
                      <LineChart aria-hidden size={16} strokeWidth={1.75} className="text-texto-3" />
                    </button>
                  </th>
                  {comB && <td className="p-2 text-right font-titulo text-lg"><Diferenca ms={c.difMs} sep={sep} t={t} /></td>}
                  {colunas.map(([nome, f]) => (
                    <td key={nome} className={`p-2 text-right leading-snug whitespace-nowrap ${largo(nome)}`}>
                      <span className="block">{daVolta(par.a.nome)}{f(c.a)}</span>
                      {c.b && <span className="block text-sm text-cobre">{daVolta(par.b?.nome)}{f(c.b, c.a)}</span>}
                    </td>
                  ))}
                  <td className="text-right @4xl:hidden">
                    <button type="button" aria-expanded={aberta === c.curva} aria-label={t.detalhe.replace("{n}", nomeDaCurva(c))}
                      onClick={() => setAberta(aberta === c.curva ? null : c.curva)}
                      className="inline-grid size-11 cursor-pointer place-items-center rounded-lg text-texto-2 hover:bg-superficie-2">
                      <ChevronDown aria-hidden size={20} strokeWidth={1.75} className={aberta === c.curva ? "rotate-180" : ""} />
                    </button>
                  </td>
                </tr>
                {aberta === c.curva && (
                  <tr className="border-b border-linha @4xl:hidden">
                    <td colSpan={3} className="pb-3">
                      <dl className="grid grid-cols-[1fr_auto_auto] gap-x-5 gap-y-1 rounded-lg bg-superficie-2 p-3 text-sm">
                        {colunas.map(([nome, f]) => (
                          <div key={nome} className="contents">
                            <dt className="text-texto-2">{nome}</dt>
                            <dd className="text-right font-semibold">{daVolta(par.a.nome)}{f(c.a)}</dd>
                            <dd className="min-w-12 text-right text-cobre">{c.b && <>{daVolta(par.b?.nome)}{f(c.b, c.a)}</>}</dd>
                          </div>
                        ))}
                      </dl>
                    </td>
                  </tr>
                )}
              </Fragment>
            ))}
          </tbody>
          {comB && par.totalMs !== null && (
            <tfoot className="text-texto-2">
              {entre !== null && (
                <tr className="border-b border-linha">
                  <th scope="row" className="p-2 font-normal">{t.entre}</th>
                  <td className="p-2 text-right font-titulo text-lg"><Diferenca ms={entre} sep={sep} t={t} /></td>
                  <td colSpan={colunas.length + 1} />
                </tr>
              )}
              <tr>
                <th scope="row" className="p-2 font-semibold text-texto">{t.total}</th>
                <td className="p-2 text-right font-titulo text-lg"><Diferenca ms={par.totalMs} sep={sep} t={t} /></td>
                <td colSpan={colunas.length + 1} />
              </tr>
            </tfoot>
          )}
        </table>
      </div>
      <p className="max-w-prose text-sm text-texto-3">{t.nota}{par.numeracaoDaSessao ? (oficiais && ` ${t.oficiais}`) : ` ${t.numeracao}`}{juntas && ` ${t.juntas}`}{nota && ` ${nota}`}</p>
    </>
  );
}

export function Legenda({ par }: { par: Par }) {
  return (
    <span className="flex flex-wrap gap-x-5 gap-y-1 text-sm">
      <span className="inline-flex items-center gap-2 font-semibold"><Traco />{par.a.nome}</span>
      {par.b && <span className="inline-flex items-center gap-2 text-texto-2"><Traco b />{par.b.nome}</span>}
    </span>
  );
}

/** O traço por cima do nome: cabe na coluna estreita, mesmo com o nome de outro piloto (que a
 *  legenda mostra inteiro). */
const NomeColuna = ({ nome, b = false }: { nome: string; b?: boolean }) => (
  <span className="ml-auto flex w-fit flex-col items-end gap-1.5"><Traco b={b} /><span className="max-w-24 truncate" title={nome}>{nome}</span></span>
);

export function NumerosVoltas({ par, t, sep }: { par: Par; t: TextosAvancado["numeros"]; sep: Sep }) {
  const { a, b } = par;
  const pct = (x: number) => t.pct.replace("{x}", String(x));
  const linhas: [string, string, string][] = [[t.tempo, tempoVolta(a.tempoMs, sep), tempoVolta(b?.tempoMs, sep)]];
  for (let i = 0; i < 3; i++) {
    if (a.setores?.[i] || b?.setores?.[i]) {
      linhas.push([t.setor.replace("{n}", String(i + 1)), ...([a, b].map((x) => valor(x?.setores?.[i] || null, (ms) => segundosSemSinal(ms, sep))) as [string, string])]);
    }
  }
  const medida = (nome: string, campo: keyof NumerosVolta, f: (x: number) => string) =>
    linhas.push([nome, valor(a.numeros?.[campo] ?? null, f), valor(b?.numeros?.[campo] ?? null, f)]);
  medida(t.vmax, "vmaxKmh", (x) => `${x} km/h`);
  medida(t.aFundo, "aFundoPct", pct);
  medida(t.aTravar, "aTravarPct", pct);
  medida(t.semPedais, "semPedaisPct", pct);
  medida(t.passagens, "passagens", String);
  return (
    <>
      <table className="w-full text-left text-sm tabular-nums">
        <caption className="sr-only">{t.titulo}</caption>
        <thead>
          <tr className="border-b border-linha-forte text-texto-3">
            <th scope="col" className="py-1.5 pr-2"><span className="sr-only">{t.medida}</span></th>
            <th scope="col" className="p-1.5 align-bottom font-semibold text-texto"><NomeColuna nome={a.nome} /></th>
            {b && <th scope="col" className="py-1.5 pl-1.5 align-bottom font-normal text-texto-2"><NomeColuna nome={b.nome} b /></th>}
          </tr>
        </thead>
        <tbody>
          {linhas.map(([nome, x, y]) => (
            <tr key={nome} className="border-b border-linha">
              <th scope="row" className="py-1.5 pr-2 font-normal text-texto-2">{nome}</th>
              <td className="p-1.5 text-right font-semibold whitespace-nowrap">{x}</td>
              {b && <td className="py-1.5 pl-1.5 text-right whitespace-nowrap text-texto-2">{y}</td>}
            </tr>
          ))}
        </tbody>
      </table>
      <p className="text-xs text-texto-3">{t.nota}{(!a.numeros || (b && !b.numeros)) && ` ${t.incompleta}`}</p>
    </>
  );
}

/** Combustível e desgaste de cada volta, com a média de cada pneu. */
export function Consumo({ consumo, compostos, t, sep }: { consumo: Arranque["consumo"]; compostos: Record<string, string>; t: TextosAvancado["consumo"]; sep: Sep }) {
  if (!consumo) return <p>{t.falhou}</p>;
  const { linhas, medias } = consumo;
  if (linhas.length === 0) return <p>{t.sem}</p>;
  const n = (x: number, casas: number) => x.toFixed(casas).replace(".", sep);
  const maximo = (f: (l: (typeof linhas)[number]) => number | null) => Math.max(...linhas.map((l) => f(l) ?? 0)) || 1;
  const [maxKg, maxPct] = [maximo((l) => l.kg), maximo((l) => l.pct)];
  const pneu = (c: number | null) => (c === null ? "—" : compostos[String(c)] ?? "—");
  const celula = (v: number | null, max: number, texto: (x: number) => string, cor: string): ReactNode => (
    <td className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2">
      <span className="flex items-center justify-end gap-3">
        {v !== null && <span aria-hidden className="hidden h-2 w-28 sm:block"><span className={`block h-full ${cor}`} style={{ width: `${(v / max) * 100}%` }} /></span>}
        <span className="min-w-16 text-right">{valor(v, texto)}</span>
      </span>
    </td>
  );
  const [kg, pct] = [(x: number) => t.kg.replace("{x}", n(x, 2)), (x: number) => t.pontos.replace("{x}", n(x, 1))];
  return (
    <>
      <div className="relative max-h-96 overflow-auto" tabIndex={0} role="group" aria-labelledby="avancado-consumo">
        <table className="w-full max-w-3xl text-left text-sm tabular-nums">
          <caption className="sr-only">{t.titulo}</caption>
          <thead className="sticky top-0 bg-superficie text-texto-3 shadow-[0_1px_0_var(--linha-forte)]">
            <tr>
              <th scope="col" className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2">{t.volta}</th>
              <th scope="col" className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2">{t.pneu}</th>
              <th scope="col" className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2 text-right">{t.combustivel}</th>
              <th scope="col" className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2 text-right">{t.desgaste}</th>
            </tr>
          </thead>
          <tbody>
            {linhas.map((l) => (
              <tr key={l.n} className="border-b border-linha">
                <th scope="row" className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2 font-normal">{l.n}</th>
                <td className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2">{pneu(l.composto)}</td>
                {celula(l.kg, maxKg, kg, "bg-linha-forte")}
                {celula(l.pct, maxPct, pct, "bg-cobre")}
              </tr>
            ))}
          </tbody>
          {linhas.length > 1 && (
            <tfoot>
              {medias.map((m) => (
                <tr key={String(m.composto)} className="border-b border-linha font-semibold">
                  <th scope="row" className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2">{t.media}</th>
                  <td className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2">{pneu(m.composto)}</td>
                  <td className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2 text-right">{valor(m.kg, kg)}</td>
                  <td className="px-[3px] py-2 first:pl-0 last:pr-0 @2xl:px-2 text-right">{valor(m.pct, pct)}</td>
                </tr>
              ))}
            </tfoot>
          )}
        </table>
      </div>
      <p className="max-w-prose text-sm text-texto-3">{t.nota}</p>
    </>
  );
}
