"use client";

import { useMemo, useState } from "react";
import { TriangleAlert } from "lucide-react";
import { HTML_LANG } from "@/i18n/config";
import type { CurvaAvancada, Par, Serie } from "@/lib/avancado-grafico";
import {
  componentes, danos, diferencaRodas, escala, escalaRodas, ligado, maximo, passagens, pontas, porRoda, RODAS, subidas, toquesNoLimitador,
  type CarroDaVolta, type RespostaExtras,
} from "@/lib/extras-ecra";
import type { Coluna, ExtrasFicheiro, Rodas } from "@/lib/extras-formato";
import { Cartao } from "../../../../_painel/blocos";
import { type CanalCarro, Conjunto, type FaixaCarro, Grafico, noMetro, type Pista, Valor } from "./conjunto";
import { Tentar } from "./esqueleto";
import { useVolta } from "./leitor";
import { MapaCursor } from "./mapa-cursor";
import { Barra, Deslizador, EixoMetros, onde, usePalco } from "./palco";
import type { PropsExtra } from "./separadores";

type T = RespostaExtras["textos"]["carro"];
/** Números na língua do piloto, com `casas` decimais. */
type Num = (v: number, casas?: number) => string;

/** O que o carro fez na volta: motor e caixa, pneus e travões, bateria, danos. Cada parte só aparece
 *  se foi medida. */
export default function Carro({ extras, leitor, modo, base, lang, sep, metros, volta, par, mapa, aCarregar, cursor, janela, mudarJanela, escolherVolta, estado }: PropsExtra) {
  const t = extras.textos.carro;
  const num = useMemo<Num>(() => {
    const f = [0, 1, 2].map((n) => new Intl.NumberFormat(HTML_LANG[lang], { minimumFractionDigits: n, maximumFractionDigits: n }));
    return (v, casas = 0) => f[casas].format(v).replace("-", "−");
  }, [lang]);
  const numero = base.voltas.find((v) => v.id === volta)?.n ?? 0;
  const carro = extras.linhas.find((l) => l.numero === numero)?.carro;
  const { ficheiro, tentar } = useVolta(leitor, extras.ficheiros.includes(numero) ? volta : null);
  // As cores das curvas no mapa são da comparação de voltas: aqui não dizem nada.
  const curvas = useMemo<CurvaAvancada[]>(() => par?.curvas.map((c) => ({ ...c, difMs: null })) ?? [], [par]);
  const tem = (n: number) => extras.ficheiros.includes(n) || extras.linhas.some((l) => l.numero === n);
  const f = ficheiro === "falhou" ? null : ficheiro;
  const pista: Pista | null = par && f ? {
    curvas, mapa, comprimentoM: par.comprimentoM, cursor, janela, mudarJanela, t: base.textos.graficos, sep, metros,
  } : null;
  return (
    <div aria-busy={aCarregar} className={`flex flex-col gap-5 ${aCarregar ? "opacity-50" : ""}`}>
      <Cartao>
        <div className="max-w-md">{escolherVolta(t.volta, (n) => !tem(n) && t.semDados)}</div>
        {estado}
        {!tem(numero) && <p>{t.semVolta}</p>}
        {ficheiro === undefined && <p role="status" className="text-texto-2">{base.textos.separadores.aCarregar}</p>}
        {ficheiro === "falhou" && (
          <div role="alert" className="flex flex-col items-start gap-2"><p>{base.textos.separadores.falhou}</p><Tentar t={modo} onClick={tentar} /></div>
        )}
        {ficheiro === null && carro && <p className="text-texto-2">{t.semPista}</p>}
      </Cartao>
      <MotorECaixa par={par} f={f ?? null} carro={carro} pista={pista} t={t} num={num} />
      <PneusETravoes f={f ?? null} carro={carro} pista={pista} t={t} num={num} compostos={extras.compostos} />
      <Bateria f={f ?? null} carro={carro} pista={pista} t={t} num={num} />
      <Danos carro={carro} t={t} num={num} />
    </div>
  );
}

/** Os números da volta, em grande. Só os que se mediram. */
function Numeros({ lista }: { lista: [string, string | null | false | undefined][] }) {
  const ha = lista.filter(([, v]) => v);
  return ha.length > 0 && (
    <dl className="grid grid-cols-2 gap-x-6 gap-y-3 @2xl:grid-cols-4">
      {ha.map(([nome, v]) => (
        <div key={nome} className="flex flex-col">
          <dt className="text-sm text-texto-3">{nome}</dt>
          <dd className="font-titulo text-3xl leading-tight font-bold tabular-nums">{v}</dd>
        </div>
      ))}
    </dl>
  );
}

type Parte = { f: ExtrasFicheiro | null; carro: CarroDaVolta | undefined; pista: Pista | null; t: T; num: Num };

/** Um canal com a escala tirada dos próprios valores. `null`: não veio, ou veio vazio. */
function canal(s: Coluna | undefined, passo: number, c: Pick<CanalCarro, "id" | "nome" | "unidade" | "altura" | "f">, desde?: number): CanalCarro | null {
  const max = maximo(s);
  if (!s || max === null) return null;
  const e = escala(desde ?? Math.min(...s.filter((v) => v !== null)), max);
  // Um bocado de folga em cima: o traço no máximo não fica cortado ao meio.
  return { ...c, s, passo, ...e, max: e.max + (e.max - e.min) * 0.04 };
}

function MotorECaixa({ par, f, carro, pista, t, num }: Parte & { par: Par | null }) {
  const c = f?.canais;
  const [passo, lento] = [f?.passoRapidoM ?? 5, f?.passoLentoM ?? 20];
  const g = pista?.t;
  const contas = useMemo(() => {
    if (!par) return null;
    const { mu, ac } = par.canaisA;
    const trocas = passagens(mu, par.passo, c?.rpm, passo);
    return { trocas, subidas: subidas(trocas), toques: toquesNoLimitador(c?.rpm, passo, ac, mu, par.passo) };
  }, [par, c, passo]);
  const canais = useMemo<CanalCarro[]>(() => {
    if (!par || !c || !contas) return [];
    const { v, mu } = par.canaisA;
    const inteiro = (x: number) => num(x);
    const rpm = canal(c.rpm, passo, { id: "rpm", nome: t.caixa.rpm, unidade: "rpm", altura: "h-32 @4xl:h-44", f: inteiro });
    const maior = Math.max(6, maximo(mu) ?? 0);
    return [
      canal(v, par.passo, { id: "v", nome: g?.v ?? "", unidade: "km/h", altura: "h-24 @4xl:h-28", f: inteiro }),
      rpm && {
        ...rpm,
        pontos: contas.trocas.flatMap((x) => {
          const y = x.rpm ?? noMetro(rpm, x.em);
          return y === null ? [] : [{ em: x.rpmEm, v: y, cheio: x.para > x.de }];
        }),
        faixas: contas.toques?.map((x): [number, number] => [x.de, x.ate]),
        legenda: (
          <>
            <span className="inline-flex items-center gap-1.5"><span aria-hidden className="size-2 rounded-full bg-texto" />{t.caixa.subida}</span>
            <span className="inline-flex items-center gap-1.5"><span aria-hidden className="size-2 rounded-full border-2 border-texto" />{t.caixa.descida}</span>
            {!!contas.toques?.length && <span className="inline-flex items-center gap-1.5"><span aria-hidden className="h-3 w-4 bg-amarelo/40" />{t.caixa.noLimitador}</span>}
          </>
        ),
      },
      {
        id: "mu", nome: g?.mu ?? "", s: mu, passo: par.passo, altura: "h-14 @4xl:h-16", min: 0.5, max: maior + 0.5, degraus: true,
        grelha: maior >= 8 ? [2, 5, 8] : [2, 4, 6], f: (x) => (x === 0 ? g?.neutro ?? "" : x < 0 ? g?.marchaAtras ?? "" : String(x)),
      } satisfies CanalCarro,
      canal(c.ice_kw, passo, { id: "ice", nome: t.caixa.potencia, unidade: "kW", altura: "h-16 @4xl:h-20", f: inteiro }, 0),
      canal(c.motor_c, lento, { id: "motor", nome: t.caixa.temperatura, unidade: "°C", altura: "h-16 @4xl:h-20", f: inteiro }),
    ].filter((x) => x !== null);
  }, [par, c, contas, passo, lento, t, num, g]);
  const estados = useMemo<FaixaCarro[]>(() => (["drs", "aero", "ultrapassagem"] as const).flatMap((id) => {
    const trocos = ligado(c?.[id], passo);
    return trocos ? [{ id, nome: t.caixa[id], s: c?.[id] as Serie, passo, trocos }] : [];
  }), [c, passo, t]);

  const [rpmMax, motorMax] = [carro?.rpm_max ?? maximo(c?.rpm), carro?.motor_max_c ?? maximo(c?.motor_c)];
  if (!f && rpmMax === null && motorMax === null) return null;
  return (
    <Cartao titulo={t.caixa.titulo} idTitulo="avancado-caixa">
      <Numeros lista={[
        [t.caixa.passagens, par?.a.numeros && num(par.a.numeros.passagens)],
        [t.caixa.limitador, contas?.toques && num(contas.toques.length)],
        [t.caixa.rpmMax, rpmMax !== null && num(rpmMax)],
        [t.caixa.motorMax, motorMax !== null && `${num(motorMax)} °C`],
      ]} />
      {pista && (
        <div className="grid grid-cols-1 gap-6 @4xl:grid-cols-[minmax(0,1fr)_19rem]">
          <Conjunto canais={canais} estados={estados} pista={pista} rotulo={t.caixa.titulo} nomes={t.caixa} />
          <aside className="flex flex-col gap-5 @4xl:sticky @4xl:top-4 @4xl:self-start">
            {pista.mapa && (
              <div className="hidden @4xl:block">
                <MapaCursor mapa={pista.mapa} comprimentoM={pista.comprimentoM} curvas={pista.curvas} janela={pista.janela} cursor={pista.cursor} rotulo={pista.t.mapa} />
              </div>
            )}
            {!!contas?.subidas.length && (
              <section aria-labelledby="avancado-subidas" className="flex flex-col gap-2">
                <h3 id="avancado-subidas" className="font-titulo text-xl font-bold">{t.caixa.subidas}</h3>
                <table className="w-full text-left text-sm tabular-nums">
                  <thead>
                    <tr className="border-b border-linha-forte text-texto-3">
                      <th scope="col" className="py-1.5 pr-2 font-semibold">{t.caixa.mudanca}</th>
                      {[t.caixa.vezes, t.caixa.media, t.caixa.menor, t.caixa.maior].map((x) => <th key={x} scope="col" className="p-1.5 text-right font-semibold last:pr-0">{x}</th>)}
                    </tr>
                  </thead>
                  <tbody>
                    {contas.subidas.map((x) => (
                      <tr key={x.de} className="border-b border-linha">
                        <th scope="row" className="py-1.5 pr-2 font-normal whitespace-nowrap">{x.de} → {x.para}</th>
                        <td className="p-1.5 text-right">{x.vezes}</td>
                        <td className="p-1.5 text-right font-semibold">{num(x.media)}</td>
                        <td className="p-1.5 text-right">{num(x.min)}</td>
                        <td className="py-1.5 pl-1.5 text-right">{num(x.max)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </section>
            )}
          </aside>
        </div>
      )}
      {pista && <p id="avancado-teclado" className="hidden text-sm text-texto-3 @4xl:block">{pista.t.teclado}</p>}
      {contas?.toques && <p className="max-w-prose text-sm text-texto-3">{t.caixa.nota}</p>}
    </Cartao>
  );
}

const MEDIDAS = [
  { id: "interior", canal: "pneu_int_c", unidade: "°C", casas: 0 },
  { id: "superficie", canal: "pneu_sup_c", unidade: "°C", casas: 0 },
  { id: "travoes", canal: "travao_c", unidade: "°C", casas: 0 },
  { id: "pressao", canal: "pressao_psi", unidade: "psi", casas: 1 },
] as const;

function PneusETravoes({ f, carro, pista, t, num, compostos }: Parte & { compostos: Record<string, string> }) {
  const [escolhida, setEscolhida] = useState<(typeof MEDIDAS)[number]["id"]>("interior");
  const ha = MEDIDAS.filter((m) => f?.canais[m.canal]?.some((r) => maximo(r) !== null));
  const medida = ha.find((m) => m.id === escolhida) ?? ha[0];
  const { ini, fim } = carro ?? {};
  const linhas: [string, (number | null)[] | null, number][] = [];
  const junta = (nome: string, v: (number | null)[] | null, casas = 0) => v && linhas.push([nome, v, casas]);
  const daPista = (r: Rodas | undefined, q: (c: Coluna) => number | null) => porRoda(r?.map(q));
  const [d0, d1] = [porRoda(ini?.desg), porRoda(fim?.desg)];
  const c = f?.canais;
  const l = t.pneus.linhas;
  junta(l.desgIni, d0, 1);
  junta(l.desgFim, d1, 1);
  junta(l.desgMais, diferencaRodas(d0, d1), 1);
  junta(l.intIni, daPista(c?.pneu_int_c, (x) => pontas(x).ini));
  junta(l.intFim, daPista(c?.pneu_int_c, (x) => pontas(x).fim));
  junta(l.intMax, porRoda(carro?.pneu_max_c) ?? daPista(c?.pneu_int_c, maximo));
  junta(l.supMax, daPista(c?.pneu_sup_c, maximo));
  junta(l.psiIni, daPista(c?.pressao_psi, (x) => pontas(x).ini), 1);
  junta(l.psiFim, daPista(c?.pressao_psi, (x) => pontas(x).fim), 1);
  junta(l.travMax, porRoda(carro?.travao_max_c) ?? daPista(c?.travao_c, maximo));
  junta(l.travDano, porRoda(fim?.trav));
  junta(l.bolhas, porRoda(fim?.bolhas));
  if (!linhas.length && !medida) return null;
  const pneu = fim?.comp === undefined ? undefined : compostos[String(fim.comp)];
  return (
    <Cartao titulo={t.pneus.titulo} idTitulo="avancado-pneus">
      {pneu && fim?.idade !== undefined && (
        <p>{(fim.idade === 1 ? t.pneus.jogoUma : t.pneus.jogo.replace("{n}", String(fim.idade))).replace("{pneu}", pneu)}</p>
      )}
      {medida && pista && (
        <>
          <p className="text-sm text-texto-3">{t.pneus.texto}</p>
          <div role="group" aria-label={t.pneus.medida} className="flex flex-wrap gap-2">
            {ha.map((m) => (
              <button key={m.id} type="button" aria-pressed={m === medida} onClick={() => setEscolhida(m.id)}
                className={`min-h-11 cursor-pointer rounded-lg border px-4 text-sm ${m === medida ? "border-texto bg-superficie-2 font-semibold" : "border-linha text-texto-2 hover:border-linha-forte"}`}>
                {t.pneus[m.id]}
              </button>
            ))}
          </div>
          <QuatroRodas key={medida.id} rodas={f?.canais[medida.canal] as Rodas} passo={f?.passoLentoM ?? 20} nome={t.pneus[medida.id]} unidade={medida.unidade}
            f={(v) => num(v, medida.casas)} pista={pista} t={t} />
        </>
      )}
      {linhas.length > 0 && (
        <table className="w-full text-left tabular-nums @4xl:max-w-3xl">
          <caption className="pb-2 text-left font-titulo text-xl font-bold">{t.pneus.tabela}</caption>
          <thead>
            <tr className="border-b border-linha-forte text-sm text-texto-3">
              <th scope="col" className="py-2 pr-2">{t.pneus.coluna}</th>
              {RODAS.map(({ id }) => (
                <th key={id} scope="col" className="px-1 py-2 text-right last:pr-0 @2xl:px-2">
                  <span aria-hidden className="@2xl:hidden">{t.pneus.curtas[id]}</span>
                  <span className="sr-only @2xl:not-sr-only">{t.pneus.rodas[id]}</span>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {linhas.map(([nome, v, casas]) => {
              // A roda mais alta fica a negrito, se não estiverem todas iguais.
              // Conta o que está escrito: 1,62 e 1,58 leem-se os dois "1,6".
              const escrito = (x: number) => Number(x.toFixed(casas));
              const lidos = (v ?? []).filter((x) => x !== null).map(escrito);
              const maior = Math.max(...lidos);
              const destaca = lidos.length > 1 && Math.min(...lidos) !== maior;
              return (
                <tr key={nome} className="border-b border-linha">
                  <th scope="row" className="py-2 pr-2 text-sm font-normal text-texto-2 @2xl:text-base">{nome}</th>
                  {v?.map((x, i) => (
                    <td key={RODAS[i].id} className={`px-1 py-2 text-right last:pr-0 @2xl:px-2 ${destaca && x !== null && escrito(x) === maior ? "font-bold" : ""}`}>{x === null ? "—" : num(x, casas)}</td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </Cartao>
  );
}

/** As quatro rodas na mesma escala, no sítio que têm no carro visto de cima. */
function QuatroRodas({ rodas, passo, nome, unidade, f, pista, t }: {
  rodas: Rodas; passo: number; nome: string; unidade: string; f: (v: number) => string; pista: Pista; t: T;
}) {
  const { curvas, mapa, comprimentoM, cursor, janela, mudarJanela, sep, metros } = pista;
  const p = usePalco({ passo: 5, comprimentoM, curvas, cursor, janela, mudarJanela });
  const canais = useMemo(() => {
    const e = escalaRodas(rodas) ?? { min: 0, max: 1, grelha: [] };
    return RODAS.map((r): CanalCarro => ({ id: r.id, nome: t.pneus.rodas[r.id], unidade, f, s: rodas[r.i], passo, altura: "h-24 @4xl:h-32", ...e }));
  }, [rodas, passo, unidade, f, t]);
  const texto = (d: number) => [`${onde(curvas, d, pista.t)}, ${metros(d)}`, ...canais.map((c) => {
    const v = noMetro(c, d);
    return `${c.nome} ${v === null ? "—" : `${f(v)} ${unidade}`}`;
  })].join("; ");
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <Barra p={p} mapa={mapa} comprimentoM={comprimentoM} curvas={curvas} janela={janela} cursor={cursor} dif={null} passo={5} t={pista.t} sep={sep} metros={metros} />
      <Deslizador cursor={cursor} comprimentoM={comprimentoM} rotulo={`${t.pneus.titulo}: ${nome}`} texto={texto} descricao="avancado-teclado"
        className="grid grid-cols-2 gap-x-3 gap-y-3 @2xl:gap-x-6" {...p.eventos}>
        {canais.map((c, i) => (
          <div key={c.id} className="flex min-w-0 flex-col justify-end">
            <div aria-hidden className="ml-9 flex flex-col justify-between gap-x-2 text-sm leading-5 @2xl:flex-row @2xl:items-baseline">
              <span className="text-texto-2">{c.nome}</span>
              <span className="font-titulo text-base font-semibold whitespace-nowrap tabular-nums"><Valor c={c} cursor={cursor} /></span>
            </div>
            <Grafico c={c} p={p} cursor={cursor} curvas={curvas} />
            {i > 1 && <EixoMetros j={p.j} metros={metros} meta={pista.t.meta} maximo={3} />}
          </div>
        ))}
      </Deslizador>
    </div>
  );
}

function Bateria({ f, carro, pista, t, num }: Parte) {
  const c = f?.canais;
  const passo = f?.passoRapidoM ?? 5;
  const canais = useMemo(() => [
    canal(c?.ers_kj?.map((v) => (v === null ? null : v / 1000)), passo, { id: "ers", nome: t.bateria.energia, unidade: "MJ", altura: "h-24 @4xl:h-28", f: (v) => num(v, 1) }, 0),
    canal(c?.mguk_kw, passo, { id: "mguk", nome: t.bateria.eletrico, unidade: "kW", altura: "h-16 @4xl:h-20", f: (v) => num(v) }, Math.min(0, ...(c?.mguk_kw ?? []).filter((v) => v !== null))),
  ].filter((x) => x !== null), [c, passo, t, num]);
  const mj = (v: number | undefined) => v !== undefined && `${num(v, 1)} MJ`;
  const recuperada = [carro?.ers_mguk_mj, carro?.ers_mguh_mj].filter((v) => v !== undefined);
  const numeros: [string, string | false][] = [
    [t.bateria.inicio, mj(carro?.ini?.ers_mj)], [t.bateria.fim, mj(carro?.fim?.ers_mj)], [t.bateria.gasta, mj(carro?.ers_gasto_mj)],
    [t.bateria.recuperada, recuperada.length > 0 && mj(recuperada.reduce((a, b) => a + b, 0))],
  ];
  if (!canais.length && !numeros.some(([, v]) => v)) return null;
  return (
    <Cartao titulo={t.bateria.titulo} idTitulo="avancado-bateria">
      <Numeros lista={numeros} />
      {pista && canais.length > 0 && <Conjunto canais={canais} pista={pista} rotulo={t.bateria.titulo} nomes={t.caixa} />}
    </Cartao>
  );
}

/** Uma percentagem com a barra por baixo. */
function Barras({ titulo, lista, cor, t, num }: {
  titulo: string; lista: { id: string; nome: string; ini: number | null; fim: number }[]; cor: string; t: T; num: Num;
}) {
  return (
    <section className="flex flex-col gap-2">
      <h3 className="font-titulo text-xl font-bold">{titulo}</h3>
      <ul className="flex flex-col gap-2.5">
        {lista.map((x) => (
          <li key={x.id} className="flex flex-col gap-1">
            <span className="flex flex-wrap items-baseline justify-between gap-x-3">
              <span>{x.nome}</span>
              <span className="text-sm text-texto-2 tabular-nums">
                {x.ini !== null && x.fim > x.ini && `${t.danos.nesta.replace("{x}", `${num(x.fim - x.ini)} %`)} · `}
                <span className="font-titulo text-lg font-semibold text-texto">{num(x.fim)} %</span>
              </span>
            </span>
            <span aria-hidden className="h-1.5 w-full overflow-hidden rounded-full bg-superficie-2">
              <span className={`block h-full ${cor}`} style={{ width: `${Math.min(x.fim, 100)}%` }} />
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Danos({ carro, t, num }: Pick<Parte, "carro" | "t" | "num">) {
  const d = danos(carro);
  const partes = componentes(carro);
  if (!d && !partes.length) return null;
  return (
    <Cartao titulo={t.danos.titulo} idTitulo="avancado-danos">
      <div className="grid grid-cols-1 gap-x-10 gap-y-6 @2xl:grid-cols-2">
        {d && (d.pecas.length + d.avarias.length === 0 ? <p>{t.danos.sem}</p> : (
          <div className="flex flex-col gap-3">
            {d.avarias.map((a) => (
              <p key={a} className="flex items-center gap-2 font-semibold"><TriangleAlert aria-hidden size={18} strokeWidth={1.75} className="shrink-0 text-amarelo" />{t.danos.avarias[a]}</p>
            ))}
            {d.pecas.length > 0 && <Barras titulo={t.danos.danos} lista={d.pecas.map((x) => ({ ...x, nome: t.danos.pecas[x.id] }))} cor="bg-vermelho-dado" t={t} num={num} />}
          </div>
        ))}
        {partes.length > 0 && <Barras titulo={t.danos.componentes} lista={partes.map((x) => ({ ...x, nome: t.danos.partes[x.id] }))} cor="bg-cobre" t={t} num={num} />}
      </div>
    </Cartao>
  );
}
