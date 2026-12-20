"use client";

import { useActionState, useEffect, useRef } from "react";
import { type EstadoDebrief, falarComEngenheiro } from "./debrief-acoes";

type Textos = {
  texto: string; comecar: string; engenheiro: string; piloto: string; mensagem: string; exemplo: string;
  enviar: string; aPensar: string; decisoes: string; aviso: string;
  tipos: Record<string, string>;
  erros: Record<string, string>;
};

const botao = "min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white disabled:cursor-wait disabled:opacity-60";

/** A conversa do debrief: o engenheiro começa, o piloto responde, as decisões ficam. */
export function Debrief({ lang, sessao, inicial, semPlano, t }: {
  lang: string; sessao: string; inicial: EstadoDebrief; semPlano: boolean; t: Textos;
}) {
  const [estado, acao, aEnviar] = useActionState<EstadoDebrief, FormData>(falarComEngenheiro, inicial);
  const caixa = useRef<HTMLTextAreaElement>(null);
  const n = estado.mensagens.length;
  const nAntes = useRef(n);
  // Resposta nova (mais mensagens do que antes) sem erro: limpa a caixa e volta a pôr lá o
  // foco, para continuar a falar. Ao abrir a página não mexe no foco nem salta para o fim.
  useEffect(() => {
    const cresceu = n > nAntes.current;
    nAntes.current = n;
    if (cresceu && !estado.erro && caixa.current) {
      caixa.current.value = "";
      caixa.current.focus();
    }
  }, [n, estado.erro]);

  const ocultos = (
    <>
      <input type="hidden" name="lang" value={lang} />
      <input type="hidden" name="sessao" value={sessao} />
    </>
  );
  const erro = estado.erro ? <p role="alert" className="border-l-4 border-vermelho-dado p-3">{t.erros[estado.erro] ?? t.erros.falhou}</p> : null;
  const estadoVivo = <p role="status" className="text-texto-2">{aEnviar ? t.aPensar : ""}</p>;

  if (n === 0 && semPlano) {
    return (
      <div className="flex flex-col gap-3">
        <p className="text-texto-2">{t.texto}</p>
        <p className="border-l-4 border-cobre p-3">{t.erros.plano}</p>
      </div>
    );
  }

  if (n === 0) {
    return (
      <form action={acao} className="flex flex-col gap-3">
        {ocultos}
        <p className="text-texto-2">{t.texto}</p>
        {erro}
        <button type="submit" disabled={aEnviar} className={botao}>{t.comecar}</button>
        {estadoVivo}
        <p className="text-sm text-texto-3">{t.aviso}</p>
      </form>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      <ol className="flex flex-col gap-3" aria-live="polite" aria-relevant="additions">
        {estado.mensagens.map((m, i) => (
          <li
            key={i}
            className={`max-w-prose rounded-lg p-3 ${m.papel === "engenheiro" ? "bg-fundo" : "self-end border border-linha"}`}
          >
            <p className="text-sm font-semibold text-texto-3">{m.papel === "engenheiro" ? t.engenheiro : t.piloto}</p>
            <p className="whitespace-pre-line">{m.texto}</p>
          </li>
        ))}
      </ol>
      {estado.decisoes.length > 0 && (
        <div>
          <h3 className="font-titulo text-xl font-bold">{t.decisoes}</h3>
          <ul className="list-disc pl-5">
            {estado.decisoes.map((d, i) => (
              <li key={i}><span className="font-semibold">{t.tipos[d.tipo] ?? d.tipo}:</span> {d.texto}</li>
            ))}
          </ul>
        </div>
      )}
      <form action={acao} className="flex flex-col gap-2">
        {ocultos}
        <label htmlFor="debrief-texto" className="font-semibold">{t.mensagem}</label>
        <textarea
          id="debrief-texto"
          ref={caixa}
          name="texto"
          required
          maxLength={1000}
          rows={3}
          defaultValue={estado.rascunho ?? ""}
          key={`${n}-${estado.erro ?? ""}`}
          placeholder={t.exemplo}
          className="w-full rounded-lg border border-linha-forte bg-fundo p-3"
        />
        {erro}
        <button type="submit" disabled={aEnviar} className={botao}>{t.enviar}</button>
        {estadoVivo}
      </form>
      <p className="text-sm text-texto-3">{t.aviso}</p>
    </div>
  );
}
