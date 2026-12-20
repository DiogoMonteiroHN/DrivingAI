"use client";

import { useEffect, useSyncExternalStore } from "react";

type Tema = "claro" | "escuro";
const CHAVE = "lapsmate-tema";
const EVENTO = "lapsmate-tema";

// O tema vive no localStorage (mais tarde, na conta): lido como uma "loja externa", para
// o servidor e o browser não discordarem no primeiro desenho.
function ler(): Tema {
  return localStorage.getItem(CHAVE) === "escuro" ? "escuro" : "claro";
}
function subscrever(aviso: () => void) {
  window.addEventListener(EVENTO, aviso);
  window.addEventListener("storage", aviso);
  return () => {
    window.removeEventListener(EVENTO, aviso);
    window.removeEventListener("storage", aviso);
  };
}

/** Botão claro/escuro. A escolha é sempre do utilizador (nunca do sistema). */
export function BotaoTema({ rotulo }: { rotulo: string }) {
  const tema = useSyncExternalStore<Tema>(subscrever, ler, () => "claro");

  useEffect(() => {
    document.documentElement.dataset.theme = tema;
  }, [tema]);

  function trocar() {
    localStorage.setItem(CHAVE, tema === "claro" ? "escuro" : "claro");
    window.dispatchEvent(new Event(EVENTO));
  }

  return (
    <button
      type="button"
      onClick={trocar}
      aria-label={rotulo}
      title={rotulo}
      className="min-h-11 min-w-11 border border-linha px-3 text-sm text-texto-2 hover:text-texto"
    >
      {tema === "claro" ? "☾" : "☀"}
    </button>
  );
}
