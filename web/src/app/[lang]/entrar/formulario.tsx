"use client";

import { useActionState } from "react";
import { CampoTurnstile } from "../turnstile";
import { type EstadoEntrar, pedirLink } from "./acoes";

type Textos = {
  email: string; enviar: string; enviado: string; erroEmail: string; erroCaptcha: string; muitas: string;
  erro: string; indisponivel: string; verificacao: string;
};

// O número de envios faz o CAPTCHA pedir um token novo depois de cada resposta.
// Com "erroEmail" o token não chegou a ser usado: não é preciso outro.
const comContagem = async (antes: EstadoEntrar & { n?: number }, dados: FormData) => {
  const r = await pedirLink(antes, dados);
  return { ...r, n: (antes.n ?? 0) + (r.estado === "erroEmail" ? 0 : 1) };
};

export function FormularioEntrar({ lang, seguinte, chaveSite, t }:
  { lang: string; seguinte: string; chaveSite: string | null; t: Textos }) {
  const [estado, acao, aEnviar] = useActionState(comContagem, { estado: "novo" as EstadoEntrar["estado"], n: 0 });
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
          {chaveSite && <CampoTurnstile chaveSite={chaveSite} versao={estado.n ?? 0} rotulo={t.verificacao} />}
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
