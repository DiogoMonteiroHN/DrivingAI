"use client";

import { useActionState } from "react";
import { type EstadoToken, gerarTokenDebrief } from "./acoes";

/** Gerar o código do servidor: aparece uma só vez, para copiar para a Vercel. */
export function GerarCodigo({ lang, jaExiste }: { lang: string; jaExiste: boolean }) {
  const [estado, acao, aGerar] = useActionState<EstadoToken, FormData>(gerarTokenDebrief, {});
  return (
    <form action={acao} className="flex flex-col gap-3">
      <input type="hidden" name="lang" value={lang} />
      <input type="hidden" name="jaExiste" value={jaExiste ? "1" : "0"} />
      {estado.token ? (
        <div role="status" className="flex flex-col gap-2 rounded-lg border border-linha-forte bg-fundo p-3">
          <p>Copia agora (não volta a aparecer) para a Vercel → Settings → Environment Variables, com o nome <code>DEBRIEF_SERVIDOR_TOKEN</code>, e faz um novo deploy:</p>
          <code className="break-all font-mono text-sm">{estado.token}</code>
        </div>
      ) : estado.erro === "confirmar" ? (
        <p role="alert">Marca a confirmação para gerar um código novo.</p>
      ) : estado.erro ? (
        <p role="alert">Não foi possível gerar o código.</p>
      ) : null}
      {jaExiste && !estado.token && (
        <label className="flex min-h-11 items-center gap-2">
          <input type="checkbox" name="confirmo" value="1" className="size-5" />
          Percebo que o debrief fica desligado até pôr o código novo na Vercel e fazer um novo deploy.
        </label>
      )}
      <button type="submit" disabled={aGerar} className="min-h-11 w-fit cursor-pointer rounded-lg bg-botao px-4 text-white disabled:opacity-60">
        {jaExiste ? "Gerar um código novo (o atual deixa de valer)" : "Gerar o código do servidor"}
      </button>
    </form>
  );
}
