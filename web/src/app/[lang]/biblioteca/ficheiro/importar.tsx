"use client";

import { useActionState } from "react";
import { TIPOS } from "@/lib/biblioteca";
import { ladoALado } from "@/lib/setup-ficheiro";
import { nomeParametro } from "@/lib/setup-ia";
import type { Sep } from "@/lib/tempos";
import { BotaoEnviar } from "../../conta/sessoes/[id]/botao-enviar";
import { importarFicheiros, partilharFicheiro, type EstadoImportar } from "./acoes";

/** Um setup da biblioteca com que comparar (vem da página, já lido do servidor). */
export type Base = { id: string; nome: string; descricao: string; valores: unknown };

type Textos = {
  ficheiroA: string; ficheiroB: string; comparandoCom: string; botaoLer: string; lido: string;
  erroNoB: string; erros: Record<string, string>; parametro: string; iguais: string; diferentes: string;
  diferente: string; soUm: string; partilharTitulo: string; partilharNota: string; tipo: string;
  escolher: string; botaoPartilhar: string; falta: string;
};

const botao = "min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white disabled:opacity-60";
const campo = "min-h-11 border border-linha-forte bg-superficie px-3 py-2";

export function Importar({
  lang, base, sep, t, tipos, verificacao, nomes,
}: {
  lang: string; base: Base | null; sep: Sep; t: Textos; tipos: Record<string, string>;
  verificacao: Record<string, string>; nomes: Record<string, string>;
}) {
  const [estado, acao, aLer] = useActionState<EstadoImportar, FormData>(importarFicheiros, { estado: "inicio" });
  const nome = (k: string) => nomeParametro(k, nomes);
  const num = (v: number | boolean | null) =>
    v === null ? t.falta : typeof v === "boolean" ? (v ? "✓" : "—") : String(v).replace(".", sep);
  const a = estado.estado === "ok" ? estado.a : null;
  // B: o segundo ficheiro, ou o setup da biblioteca da página.
  const b = estado.estado === "ok" ? (estado.b ?? (base ? { nome: base.nome, descricao: base.descricao, valores: base.valores } : null)) : null;
  const linhas = a ? ladoALado(a.valores, b?.valores) : [];
  const nDif = linhas.filter((l) => l.diferente).length;
  return (
    <div className="flex flex-col gap-4">
      <form action={acao} className="flex flex-col gap-3">
        <input type="hidden" name="lang" value={lang} />
        <label className="flex flex-col gap-1">
          {t.ficheiroA}
          <input type="file" name="a" required accept=".json,application/json,.sto" className={campo} />
        </label>
        {base ? (
          <p className="text-texto-2">{t.comparandoCom.replace("{setup}", base.nome)}</p>
        ) : (
          <label className="flex flex-col gap-1">
            {t.ficheiroB}
            <input type="file" name="b" accept=".json,application/json,.sto" className={campo} />
          </label>
        )}
        <button type="submit" disabled={aLer} className={botao}>{t.botaoLer}</button>
      </form>
      <div role="status" aria-live="polite">
        {estado.estado === "erro" && (
          <p className="text-vermelho-dado">
            {estado.qual === "b" ? t.erroNoB.replace("{erro}", t.erros[estado.erro]) : t.erros[estado.erro]}
          </p>
        )}
        {a && <p className="text-verde">{t.lido}</p>}
      </div>
      {a && (
        <>
          <div className="relative overflow-x-auto">
            <table className="w-full text-left">
              <caption className="sr-only">{b ? (nDif === 0 ? t.iguais : t.diferentes.replace("{n}", String(nDif))) : t.soUm}</caption>
              <thead>
                <tr className="border-b border-linha-forte align-bottom">
                  <th scope="col" className="p-2">{t.parametro}</th>
                  <th scope="col" className="p-2 text-right">
                    <span className="block break-all">{a.nome}</span>
                    <span className="block text-sm font-normal text-texto-3">{a.descricao}</span>
                  </th>
                  {b && (
                    <th scope="col" className="p-2 text-right">
                      <span className="block break-all">{b.nome}</span>
                      <span className="block text-sm font-normal text-texto-3">{b.descricao}</span>
                    </th>
                  )}
                </tr>
              </thead>
              <tbody>
                {linhas.map((l) => (
                  <tr key={`${l.chave}.${l.sub ?? ""}`} className={`border-b border-linha ${b && l.diferente ? "font-bold" : ""}`}>
                    <th scope="row" className="p-2 font-normal">
                      {nome(l.chave)}{l.sub ? ` · ${nome(l.sub)}` : ""}
                      {b && l.diferente && <span className="sr-only"> ({t.diferente})</span>}
                    </th>
                    <td className="p-2 text-right tabular-nums">{num(l.a)}</td>
                    {b && <td className="p-2 text-right tabular-nums">{num(l.b)}</td>}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {b && <p className="text-texto-2">{nDif === 0 ? t.iguais : t.diferentes.replace("{n}", String(nDif))}</p>}
          {Object.hasOwn(verificacao, a.verificacao) && <p className="text-texto-2">{verificacao[a.verificacao]}</p>}
          <form action={partilharFicheiro} className="flex flex-col gap-3 border-t border-linha pt-4">
            <h3 className="font-titulo text-xl font-bold">{t.partilharTitulo}</h3>
            <p className="text-sm text-texto-3">{t.partilharNota}</p>
            <input type="hidden" name="lang" value={lang} />
            <input type="hidden" name="ficheiro" value={a.texto} />
            {a.tipo ? (
              <p>{t.tipo}: {tipos[a.tipo] ?? a.tipo}</p>
            ) : (
              <label className="flex w-fit flex-col gap-1">
                {t.tipo}
                <select name="tipo" defaultValue="" required className={campo}>
                  <option value="" disabled>{t.escolher}</option>
                  {TIPOS.map((x) => <option key={x} value={x}>{tipos[x] ?? x}</option>)}
                </select>
              </label>
            )}
            <BotaoEnviar className={botao}>{t.botaoPartilhar}</BotaoEnviar>
          </form>
        </>
      )}
    </div>
  );
}
