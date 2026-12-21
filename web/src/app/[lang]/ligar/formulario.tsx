"use client";

import Link from "next/link";
import { useActionState, useEffect, useRef } from "react";
import { HTML_LANG, hasLocale } from "@/i18n/config";
import { type EstadoLigar, ligar } from "./acoes";

type Textos = {
  codigo: string; continuar: string; aviso: string; pedido: string; pais: string; versao: string;
  versaoDesconhecida: string; confirmar: string; cancelar: string; ok: string; invalido: string;
  limite: string; precisa2fa: string; verificar2fa: string; sessao: string; entrar: string; erro: string;
  verPcs: string;
};

const botao = "min-h-11 w-fit px-6 font-titulo font-bold uppercase tracking-wider disabled:opacity-60";

/** Código BCP 47 da língua da página (pt-PT, pt-BR…). */
const bcp47 = (lang: string) => (hasLocale(lang) ? HTML_LANG[lang] : lang);

/** "há 9 minutos" na língua da página. */
function haQuanto(lang: string, segundos: number): string {
  const rtf = new Intl.RelativeTimeFormat(bcp47(lang), { numeric: "auto" });
  return segundos < 60 ? rtf.format(-segundos, "second") : rtf.format(-Math.round(segundos / 60), "minute");
}

export function FormularioLigar({ lang, t }: { lang: string; t: Textos }) {
  const [estado, acao, aEnviar] = useActionState<EstadoLigar, FormData>(ligar, { passo: "codigo" });
  const titulo = useRef<HTMLParagraphElement>(null);
  // Ao mudar de passo, o foco vai para o código a confirmar (não se perde no topo).
  useEffect(() => {
    if (estado.passo === "confirmar") titulo.current?.focus();
  }, [estado.passo]);

  const feito = estado.passo === "feito";
  const anuncio = <p role="status" className="text-lg">{feito ? t.ok : ""}</p>;
  if (feito) {
    return (
      <>
        {anuncio}
        <Link href={`/${lang}/conta/pcs`} className="w-fit underline">{t.verPcs}</Link>
      </>
    );
  }

  if (estado.passo === "confirmar") {
    const nomePais = estado.pais
      ? new Intl.DisplayNames([bcp47(lang)], { type: "region" }).of(estado.pais)
      : null;
    return (
      <form action={acao} className="flex max-w-xl flex-col gap-4">
        {anuncio}
        <input type="hidden" name="codigo" value={estado.codigo} />
        <p ref={titulo} tabIndex={-1} className="font-titulo text-3xl tracking-widest">
          {estado.codigo.slice(0, 4)}-{estado.codigo.slice(4)}
        </p>
        <ul className="text-texto-2">
          <li>{t.pedido.replace("{quando}", haQuanto(lang, estado.segundos))}</li>
          {nomePais && nomePais !== estado.pais && <li>{t.pais.replace("{pais}", nomePais)}</li>}
          <li>{t.versao.replace("{versao}", estado.versao ?? t.versaoDesconhecida)}</li>
        </ul>
        <p className="border-l-4 border-botao bg-superficie p-4">{t.aviso}</p>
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
      {anuncio}
      <label htmlFor="codigo" className="text-sm text-texto-2">{t.codigo}</label>
      {/* Sempre escrito à mão: nunca vem pré-preenchido de um link. */}
      <input id="codigo" name="codigo" required autoComplete="off" autoCapitalize="characters" spellCheck={false}
        maxLength={12} placeholder="XXXX-XXXX" aria-invalid={estado.erro === "invalido"}
        aria-describedby={erro ? "erro-ligar" : undefined}
        className="min-h-11 border border-linha-forte bg-superficie px-3 font-titulo text-2xl tracking-widest uppercase" />
      <p id="erro-ligar" role="alert" className="text-sm text-vermelho-dado">
        {erro ?? ""}
        {estado.erro === "sessao" && (
          <> <Link href={`/${lang}/entrar?seguinte=/${lang}/ligar`} className="underline">{t.entrar}</Link></>
        )}
        {estado.erro === "precisa2fa" && (
          <> <Link href={`/${lang}/entrar/2fa?seguinte=/${lang}/ligar`} className="underline">{t.verificar2fa}</Link></>
        )}
      </p>
      <button type="submit" name="acao" value="ver" disabled={aEnviar} className={`${botao} bg-botao text-white`}>
        {t.continuar}
      </button>
    </form>
  );
}
