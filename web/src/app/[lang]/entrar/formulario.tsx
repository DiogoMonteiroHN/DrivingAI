"use client";

import { useActionState } from "react";
import { type EstadoEntrar, pedirLink } from "./acoes";

type Textos = { email: string; enviar: string; enviado: string; erroEmail: string; erro: string; indisponivel: string };

export function FormularioEntrar({ lang, seguinte, t }: { lang: string; seguinte: string; t: Textos }) {
  const [estado, acao, aEnviar] = useActionState<EstadoEntrar, FormData>(pedirLink, { estado: "novo" });
  const enviado = estado.estado === "enviado";
  const erro = estado.estado === "novo" || enviado ? null : t[estado.estado];
  return (
    <>
      {/* Zona anunciada sempre presente: o leitor de ecrã lê a mensagem quando aparece. */}
      <p role="status" className="text-lg">{enviado ? t.enviado : ""}</p>
      {!enviado && (
        <form action={acao} className="flex max-w-md flex-col gap-3">
          <input type="hidden" name="lang" value={lang} />
          <input type="hidden" name="seguinte" value={seguinte} />
          <label htmlFor="email" className="text-sm text-texto-2">{t.email}</label>
          <input id="email" name="email" type="email" required autoComplete="email" maxLength={254}
            aria-invalid={estado.estado === "erroEmail"} aria-describedby={erro ? "erro-entrar" : undefined}
            className="min-h-11 border border-linha-forte bg-superficie px-3" />
          <p id="erro-entrar" role="alert" className="text-sm text-vermelho-dado">{erro ?? ""}</p>
          <button type="submit" disabled={aEnviar}
            className="min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white disabled:opacity-60">
            {t.enviar}
          </button>
        </form>
      )}
    </>
  );
}
