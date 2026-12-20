"use client";

import { useActionState } from "react";
import { type EstadoLigar, ligar } from "./acoes";

type Textos = {
  codigo: string; continuar: string; aviso: string; pedido: string; paisDe: string; versaoDesconhecida: string;
  confirmar: string; cancelar: string; ok: string; invalido: string; limite: string; precisa2fa: string; erro: string;
};

const botao = "min-h-11 w-fit px-6 font-titulo font-bold uppercase tracking-wider disabled:opacity-60";

export function FormularioLigar({ lang, t }: { lang: string; t: Textos }) {
  const [estado, acao, aEnviar] = useActionState<EstadoLigar, FormData>(ligar, { passo: "codigo" });

  if (estado.passo === "feito") return <p role="status" className="text-lg">{t.ok}</p>;

  if (estado.passo === "confirmar") {
    const nomePais = estado.pais ? new Intl.DisplayNames([lang === "br" ? "pt-BR" : lang], { type: "region" }).of(estado.pais) : null;
    const pedido = t.pedido
      .replace("{segundos}", String(estado.segundos))
      .replace("{pais}", nomePais ? t.paisDe.replace("{pais}", nomePais) : "")
      .replace("{versao}", estado.versao ?? t.versaoDesconhecida);
    return (
      <form action={acao} className="flex max-w-xl flex-col gap-4">
        <input type="hidden" name="codigo" value={estado.codigo} />
        <p className="font-titulo text-3xl tracking-widest">{estado.codigo.slice(0, 4)}-{estado.codigo.slice(4)}</p>
        <p>{pedido}</p>
        <p role="alert" className="border-l-4 border-botao bg-superficie p-4">{t.aviso}</p>
        <div className="flex flex-wrap gap-3">
          <button type="submit" name="acao" value="confirmar" disabled={aEnviar} className={`${botao} bg-botao text-white`}>
            {t.confirmar}
          </button>
          <button type="submit" name="acao" value="cancelar" disabled={aEnviar} className={`${botao} border border-linha-forte`}>
            {t.cancelar}
          </button>
        </div>
      </form>
    );
  }

  const erro = estado.erro ? t[estado.erro] : null;
  return (
    <form action={acao} className="flex max-w-md flex-col gap-3">
      <label htmlFor="codigo" className="text-sm text-texto-2">{t.codigo}</label>
      {/* Sempre escrito à mão: nunca vem pré-preenchido de um link. */}
      <input id="codigo" name="codigo" required autoComplete="off" autoCapitalize="characters" spellCheck={false}
        maxLength={12} placeholder="XXXX-XXXX" aria-invalid={!!erro} aria-describedby={erro ? "erro-ligar" : undefined}
        className="min-h-11 border border-linha-forte bg-superficie px-3 font-titulo text-2xl tracking-widest uppercase" />
      {erro && <p id="erro-ligar" role="alert" className="text-sm text-vermelho-dado">{erro}</p>}
      <button type="submit" name="acao" value="ver" disabled={aEnviar} className={`${botao} bg-botao text-white`}>
        {t.continuar}
      </button>
    </form>
  );
}
