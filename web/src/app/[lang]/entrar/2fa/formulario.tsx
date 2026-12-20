"use client";

import Link from "next/link";
import { useActionState } from "react";
import { type Estado2fa, verificar2fa } from "./acoes";

type Textos = {
  codigo: string; verificar: string; erroCodigo: string; semTotp: string; limite: string;
  sessao: string; entrar: string; erro: string;
};

export function Formulario2fa({ lang, seguinte, t }: { lang: string; seguinte: string; t: Textos }) {
  const [estado, acao, aEnviar] = useActionState<Estado2fa, FormData>(verificar2fa, {});
  const textos = { codigo: t.erroCodigo, limite: t.limite, semTotp: t.semTotp, sessao: t.sessao, erro: t.erro };
  const erro = estado.erro ? textos[estado.erro] : "";
  return (
    <form action={acao} className="flex max-w-md flex-col gap-3">
      <input type="hidden" name="lang" value={lang} />
      <input type="hidden" name="seguinte" value={seguinte} />
      <label htmlFor="codigo" className="text-sm text-texto-2">{t.codigo}</label>
      <input id="codigo" name="codigo" required inputMode="numeric" autoComplete="one-time-code" pattern="\d{6}"
        maxLength={7} autoFocus aria-invalid={estado.erro === "codigo"} aria-describedby="ajuda-2fa erro-2fa"
        className="min-h-11 border border-linha-forte bg-superficie px-3 font-titulo text-2xl tracking-widest" />
      <p id="erro-2fa" role="alert" className="text-sm text-vermelho-dado">
        {erro}
        {estado.erro === "sessao" && (
          <> <Link href={`/${lang}/entrar?seguinte=${encodeURIComponent(seguinte)}`} className="underline">{t.entrar}</Link></>
        )}
      </p>
      <button type="submit" disabled={aEnviar}
        className="min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white disabled:opacity-60">
        {t.verificar}
      </button>
    </form>
  );
}
