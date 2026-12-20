"use client";

import { useRouter } from "next/navigation";
import { useActionState, useEffect, useState } from "react";
import { copiarSetup, type EstadoCopiar } from "../acoes";

type Textos = { copiar: string; copiado: string; copiadoSemTexto: string; erroCopiar: string };

const botao =
  "min-h-11 w-fit bg-botao px-6 font-titulo font-bold uppercase tracking-wider text-white disabled:opacity-60";

/** "Copiar": conta a cópia no servidor e põe o setup em texto na área de transferência. */
export function BotaoCopiar({ lang, id, texto, t }: { lang: string; id: string; texto: string; t: Textos }) {
  const router = useRouter();
  const [estado, acao, aEnviar] = useActionState<EstadoCopiar, FormData>(copiarSetup, { estado: "inicio" });
  const [noTexto, setNoTexto] = useState<boolean | null>(null);
  useEffect(() => {
    // Depois de copiar, a avaliação aparece (só avalia quem copiou).
    if (estado.estado === "copiado") router.refresh();
  }, [estado, router]);
  // No próprio clique (depois de um pedido ao servidor alguns browsers já não deixam). Se a
  // área de transferência estiver bloqueada, os valores continuam na página.
  const paraTransferencia = () => {
    if (!navigator.clipboard) return setNoTexto(false);
    navigator.clipboard.writeText(texto).then(() => setNoTexto(true), () => setNoTexto(false));
  };
  const msg =
    estado.estado === "erro" ? t.erroCopiar : estado.estado === "copiado" ? (noTexto === false ? t.copiadoSemTexto : t.copiado) : "";
  return (
    <form action={acao} className="flex flex-wrap items-center gap-3">
      <input type="hidden" name="lang" value={lang} />
      <input type="hidden" name="id" value={id} />
      <button type="submit" disabled={aEnviar} onClick={paraTransferencia} className={botao}>{t.copiar}</button>
      <p role="status" className={estado.estado === "erro" ? "text-vermelho-dado" : "text-texto-2"}>{msg}</p>
    </form>
  );
}
