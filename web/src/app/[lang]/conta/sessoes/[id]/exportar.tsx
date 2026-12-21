"use client";

import Link from "next/link";
import { useState } from "react";
import { CONDICOES, TIPOS } from "@/lib/biblioteca";
import { ficheiroDoSetup } from "@/lib/setup-ficheiro";
import { type Sep, tempoVolta } from "@/lib/tempos";
import { BotaoDescarregar } from "../../../biblioteca/descarregar";

// "Setup em ficheiro" (2.8): o setup de uma volta (lido do jogo, guardado com a volta) num
// ficheiro .json do LapsMate. Feito no browser com o que a página já tem: nada vai ao servidor.

type Textos = {
  exportarTitulo: string; exportarIntro: string; avisoJogo: string; descarregar: string; descarregado: string;
  tipoOpcional: string; semTipo: string; link: string;
};

const campo = "min-h-11 border border-linha-forte bg-superficie px-3";

export function ExportarSetup({
  sessao, voltas, melhor, condicao, tipo, temperatura, lang, t, tPartilhar, condicoes, tipos, sep,
}: {
  sessao: { jogo: string; carro: string; pista: string };
  voltas: { numero: number; tempo_ms: number; setup: unknown }[];
  melhor: number | null; condicao: string | null; tipo: string | null; temperatura: number | null;
  lang: string; t: Textos; tPartilhar: { volta: string; condicao: string; escolher: string };
  condicoes: Record<string, string>; tipos: Record<string, string>; sep: Sep;
}) {
  const inicial = voltas.find((v) => v.numero === melhor) ?? voltas[0];
  const [numero, setNumero] = useState(inicial?.numero ?? 0);
  const [cond, setCond] = useState(condicao ?? "");
  const [tp, setTp] = useState(tipo ?? "");
  if (!inicial) return null;
  const volta = voltas.find((v) => v.numero === numero) ?? inicial;
  const ficheiro = ficheiroDoSetup({ ...sessao, condicao: cond, tipo: tp || null, temperatura_pista: temperatura, valores: volta.setup });
  return (
    <section id="ficheiro" aria-labelledby="ficheiro-titulo" className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-5 shadow-cartao">
      <h2 id="ficheiro-titulo" className="font-titulo text-2xl font-bold">{t.exportarTitulo}</h2>
      <p className="text-texto-2">{t.exportarIntro}</p>
      <p className="text-texto-2">{t.avisoJogo}</p>
      <div className="flex flex-wrap gap-4">
        <label className="flex flex-col gap-1">
          {tPartilhar.volta}
          <select value={numero} onChange={(e) => setNumero(Number(e.target.value))} className={campo}>
            {voltas.map((v) => <option key={v.numero} value={v.numero}>{v.numero} · {tempoVolta(v.tempo_ms, sep)}</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          {tPartilhar.condicao}
          <select value={cond} onChange={(e) => setCond(e.target.value)} required className={campo}>
            {!condicao && <option value="" disabled>{tPartilhar.escolher}</option>}
            {CONDICOES.map((c) => <option key={c} value={c}>{condicoes[c] ?? c}</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          {t.tipoOpcional}
          <select value={tp} onChange={(e) => setTp(e.target.value)} className={campo}>
            <option value="">{t.semTipo}</option>
            {TIPOS.map((x) => <option key={x} value={x}>{tipos[x] ?? x}</option>)}
          </select>
        </label>
      </div>
      {ficheiro && <BotaoDescarregar ficheiro={ficheiro} extra={`volta-${volta.numero}`} t={t} />}
      <Link href={`/${lang}/biblioteca/ficheiro`} className="w-fit underline">{t.link}</Link>
    </section>
  );
}
