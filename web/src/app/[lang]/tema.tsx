"use client";

import { useSyncExternalStore } from "react";
import { Moon, Sun } from "lucide-react";
import { type Tema, COOKIE_TEMA } from "@/i18n/config";

const EVENTO = "lapsmate-tema";

// O tema vive num cookie (mais tarde, também na conta): o servidor já desenha a página com
// ele (sem clarão do tema errado). No browser, a fonte é o atributo data-theme do <html>.
function ler(): Tema {
  return document.documentElement.dataset.theme === "escuro" ? "escuro" : "claro";
}
function subscrever(aviso: () => void) {
  window.addEventListener(EVENTO, aviso);
  return () => window.removeEventListener(EVENTO, aviso);
}

/** Botão claro/escuro. A escolha é sempre do utilizador (nunca do sistema). */
export function BotaoTema({ inicial, rotulos }: { inicial: Tema; rotulos: { claro: string; escuro: string } }) {
  const tema = useSyncExternalStore<Tema>(subscrever, ler, () => inicial);
  const proximo: Tema = tema === "claro" ? "escuro" : "claro";
  const rotulo = rotulos[proximo];

  function trocar() {
    document.documentElement.dataset.theme = proximo;
    // Um ano; só este site; nunca vai para outros sites.
    document.cookie = `${COOKIE_TEMA}=${proximo}; Path=/; Max-Age=31536000; SameSite=Lax`;
    window.dispatchEvent(new Event(EVENTO));
  }

  return (
    <button
      type="button"
      onClick={trocar}
      aria-label={rotulo}
      title={rotulo}
      className="grid min-h-11 min-w-11 cursor-pointer place-items-center rounded-full border border-linha-forte text-texto-2 transition-colors hover:text-texto"
    >
      {tema === "claro" ? <Moon aria-hidden size={18} strokeWidth={1.75} /> : <Sun aria-hidden size={18} strokeWidth={1.75} />}
    </button>
  );
}
