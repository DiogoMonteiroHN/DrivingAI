"use client";

import Link from "next/link";
import { usePathname, useSearchParams } from "next/navigation";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { Bell, ChevronDown, House, LogOut } from "lucide-react";
import { HTML_LANG, LOCALES, NOME_LINGUA, type Locale, type Tema } from "@/i18n/config";
import { BotaoTema } from "../tema";
import { sair } from "./acoes";
import { TRACO } from "./icones";

/** Menu que abre por baixo de um botão. Fecha com Escape, com um clique fora ou ao mudar
 *  de página. */
function MenuSuspenso({ botao, rotulo, children, className = "" }: {
  botao: ReactNode; rotulo: string; children: ReactNode; className?: string;
}) {
  const [aberto, setAberto] = useState(false);
  const raiz = useRef<HTMLDivElement>(null);
  const id = useId();
  const caminho = usePathname();
  const [caminhoVisto, setCaminhoVisto] = useState(caminho);
  if (caminho !== caminhoVisto) {
    setCaminhoVisto(caminho);
    setAberto(false);
  }

  useEffect(() => {
    if (!aberto) return;
    const fora = (e: PointerEvent) => {
      if (raiz.current && !raiz.current.contains(e.target as Node)) setAberto(false);
    };
    const tecla = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setAberto(false);
        raiz.current?.querySelector<HTMLButtonElement>("button")?.focus();
      }
    };
    document.addEventListener("pointerdown", fora);
    document.addEventListener("keydown", tecla);
    return () => {
      document.removeEventListener("pointerdown", fora);
      document.removeEventListener("keydown", tecla);
    };
  }, [aberto]);

  return (
    <div ref={raiz} className="relative">
      <button type="button" aria-expanded={aberto} aria-controls={id} aria-label={rotulo}
        onClick={() => setAberto((v) => !v)}
        className={`flex min-h-11 min-w-11 cursor-pointer items-center justify-center gap-2 rounded-full border border-linha bg-superficie text-texto-2 transition-colors hover:border-linha-forte hover:text-texto ${className}`}>
        {botao}
      </button>
      <div id={id} hidden={!aberto}
        className="absolute right-0 z-30 mt-2 w-72 max-w-[calc(100vw-2rem)] rounded-cartao border border-linha bg-superficie p-2 shadow-menu">
        {children}
      </div>
    </div>
  );
}

/** Avisos (sino). Ainda sem dados do servidor: mostra só "sem avisos". */
export function MenuAvisos({ t, novos = 0 }: { t: { avisos: string; semAvisos: string }; novos?: number }) {
  return (
    <MenuSuspenso rotulo={novos > 0 ? `${t.avisos} (${novos})` : t.avisos}
      className="relative"
      botao={
        <>
          <Bell aria-hidden size={20} strokeWidth={TRACO} />
          {novos > 0 && (
            <span aria-hidden className="absolute -top-0.5 -right-0.5 min-w-5 rounded-full bg-botao px-1 text-center text-xs leading-5 font-semibold text-white">
              {novos > 99 ? "99+" : novos}
            </span>
          )}
        </>
      }>
      <p className="px-3 py-3 text-sm text-texto-2">{t.semAvisos}</p>
    </MenuSuspenso>
  );
}

type TextosPerfil = { ola: string; olaSemNome: string; menuConta: string; hub: string; sair: string; idioma: string; toLight: string; toDark: string };

/** Perfil: saudação, Hub, língua, tema e sair. */
export function MenuPerfil({ lang, nome, plano, tema, t }: {
  lang: Locale; nome: string | null; plano: string | null; tema: Tema; t: TextosPerfil;
}) {
  const caminho = usePathname();
  const pesquisa = useSearchParams().toString();
  const inicial = (nome ?? "?").trim().charAt(0).toLocaleUpperCase(HTML_LANG[lang]) || "?";
  const saudacao = nome ? t.ola.replace("{nome}", nome) : t.olaSemNome;
  return (
    <MenuSuspenso rotulo={t.menuConta} className="pr-3 pl-1"
      botao={
        <>
          <span aria-hidden className="grid size-9 place-items-center rounded-full bg-texto font-titulo text-lg font-bold text-fundo">{inicial}</span>
          <span className="hidden flex-col items-start text-left leading-tight sm:flex">
            <span className="text-sm font-semibold text-texto">{saudacao}</span>
            {plano && <span className="text-xs text-texto-3">{plano}</span>}
          </span>
          <ChevronDown aria-hidden size={16} strokeWidth={2} />
        </>
      }>
      <div className="flex flex-col gap-1">
        <p className="px-3 pt-2 pb-1 text-sm font-semibold sm:hidden">{saudacao}</p>
        <Link href={`/${lang}/conta`} className="flex min-h-11 items-center gap-3 rounded-lg px-3 text-texto-2 hover:bg-superficie-2 hover:text-texto">
          <House aria-hidden size={18} strokeWidth={TRACO} />{t.hub}
        </Link>
        <div className="flex items-center justify-between gap-2 border-t border-linha px-3 pt-2">
          <nav aria-label={t.idioma} className="flex flex-wrap">
            {LOCALES.map((l) => (
              <Link key={l} href={caminho.replace(/^\/[a-z]{2}(?=\/|$)/, `/${l}`) + (pesquisa ? `?${pesquisa}` : "")} hrefLang={HTML_LANG[l]} lang={HTML_LANG[l]}
                aria-label={NOME_LINGUA[l]} aria-current={l === lang ? "page" : undefined}
                className={`grid min-h-11 min-w-10 place-items-center text-sm uppercase tracking-wider ${l === lang ? "font-semibold text-texto" : "text-texto-3 hover:text-texto"}`}>
                {l}
              </Link>
            ))}
          </nav>
          <BotaoTema inicial={tema} rotulos={{ claro: t.toLight, escuro: t.toDark }} />
        </div>
        <form action={sair} className="border-t border-linha pt-1">
          <input type="hidden" name="lang" value={lang} />
          <button type="submit" className="flex min-h-11 w-full cursor-pointer items-center gap-3 rounded-lg px-3 text-texto-2 hover:bg-superficie-2 hover:text-texto">
            <LogOut aria-hidden size={18} strokeWidth={TRACO} />{t.sair}
          </button>
        </form>
      </div>
    </MenuSuspenso>
  );
}
