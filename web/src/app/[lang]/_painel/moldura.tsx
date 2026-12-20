"use client";

import Image from "next/image";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { type ReactNode, useEffect, useState, useSyncExternalStore } from "react";
import { ChevronLeft, PanelLeft } from "lucide-react";
import type { Locale } from "@/i18n/config";
import { CAMINHO_HUB, localizar } from "@/lib/modulos";
import { marcarModuloVisto } from "./acoes";
import { COR_MODULO, ICONE_MODULO, ICONE_PAGINA, TRACO } from "./icones";

type Textos = {
  hub: string; voltarHub: string; esconderLateral: string; mostrarLateral: string; emBreve: string; saltar: string;
  modulos: Record<string, string>; paginas: Record<string, string>;
};

const CHAVE_LATERAL = "lapsmate-lateral";
const ECRA_LARGO = "(min-width: 1024px)";
const EVENTO_LATERAL = "lapsmate-lateral";

// Estado guardado fora do React (browser): lido com useSyncExternalStore, sem efeitos.
function subscreverLargo(aviso: () => void) {
  const m = window.matchMedia(ECRA_LARGO);
  m.addEventListener("change", aviso);
  return () => m.removeEventListener("change", aviso);
}
const lerLargo = () => window.matchMedia(ECRA_LARGO).matches;
function subscreverLateral(aviso: () => void) {
  window.addEventListener(EVENTO_LATERAL, aviso);
  return () => window.removeEventListener(EVENTO_LATERAL, aviso);
}
function lerRecolhida() {
  try {
    return localStorage.getItem(CHAVE_LATERAL) === "recolhida";
  } catch {
    return false; // sem armazenamento: fica aberta
  }
}
function guardarRecolhida(v: boolean) {
  try {
    localStorage.setItem(CHAVE_LATERAL, v ? "recolhida" : "aberta");
  } catch {
    /* sem armazenamento: vale só até mudar de página */
  }
  window.dispatchEvent(new Event(EVENTO_LATERAL));
}

/** Logótipo (monograma + nome), leva ao Hub. Os dois ícones existem; o CSS mostra o do tema. */
function Logo({ lang, rotulo }: { lang: Locale; rotulo: string }) {
  return (
    <Link href={`/${lang}${CAMINHO_HUB}`} aria-label={rotulo} className="flex min-h-11 items-center gap-2">
      <Image src="/lapsmate-icone-claro.png" alt="" width={30} height={30} className="logo-claro" />
      <Image src="/lapsmate-icone-escuro.png" alt="" width={30} height={30} className="logo-escuro" />
      <span className="font-marca text-xl font-bold italic">LapsMate</span>
    </Link>
  );
}

/** A moldura de todas as páginas com conta: barra de cima e, dentro de um módulo, a barra
 *  lateral com as páginas desse módulo. No Hub não há barra lateral. */
export function Moldura({ lang, t, direita, comConta, children }: {
  lang: Locale; t: Textos; direita: ReactNode; comConta: boolean; children: ReactNode;
}) {
  const caminho = usePathname();
  const aqui = localizar(caminho);
  const idModulo = aqui?.modulo.id ?? null;
  const router = useRouter();

  // Abrir um módulo zera o contador dele no Hub (e lê os avisos desse módulo).
  useEffect(() => {
    if (!comConta || !idModulo) return;
    // Depois de marcar, volta a pedir a moldura para o sino deixar de contar esses avisos.
    marcarModuloVisto(idModulo).then(() => router.refresh(), () => {});
  }, [comConta, idModulo, router]);
  // Ecrã largo: a lateral está à vista e pode recolher-se (fica lembrado neste browser).
  // Ecrã estreito: abre por cima do conteúdo e fecha ao escolher uma página.
  const recolhidaGuardada = useSyncExternalStore(subscreverLateral, lerRecolhida, () => false);
  const [recolhidaAgora, setRecolhidaAgora] = useState<boolean | null>(null);
  const recolhida = recolhidaAgora ?? recolhidaGuardada;
  const largo = useSyncExternalStore(subscreverLargo, lerLargo, () => true);
  const [aberta, setAberta] = useState(false);
  const [caminhoVisto, setCaminhoVisto] = useState(caminho);
  if (caminho !== caminhoVisto) {
    setCaminhoVisto(caminho);
    setAberta(false);
  }

  useEffect(() => {
    if (!aberta) return;
    // Gaveta aberta no telemóvel: o foco entra nela (o resto fica inerte, ver abaixo).
    document.querySelector<HTMLElement>("#lateral a")?.focus();
    const tecla = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setAberta(false);
      // Depois de o resto deixar de estar inerte, o foco volta ao botão da lateral.
      setTimeout(() => document.querySelector<HTMLElement>('[aria-controls="lateral"]')?.focus(), 0);
    };
    document.addEventListener("keydown", tecla);
    return () => document.removeEventListener("keydown", tecla);
  }, [aberta]);

  function alternar() {
    if (largo) {
      const nova = !recolhida;
      setRecolhidaAgora(nova);
      guardarRecolhida(nova);
    } else {
      setAberta((v) => !v);
    }
  }

  const saltar = (
    <a href="#conteudo" className="sr-only z-50 rounded-lg bg-superficie px-4 py-3 focus:not-sr-only focus:fixed focus:top-2 focus:left-2">
      {t.saltar}
    </a>
  );

  if (!aqui) {
    return (
      <div className="flex min-h-dvh flex-col">
        {saltar}
        <header className="flex flex-wrap items-center justify-between gap-3 border-b border-linha bg-superficie px-4 py-2 sm:px-6">
          <Logo lang={lang} rotulo={t.hub} />
          <div className="flex items-center gap-2">{direita}</div>
        </header>
        <main id="conteudo" className="flex flex-1 flex-col">{children}</main>
      </div>
    );
  }

  const { modulo, pagina: atual } = aqui;
  const cor = COR_MODULO[modulo.cor];
  const IconeModulo = ICONE_MODULO[modulo.id];
  const visivel = `${aberta ? "flex" : "hidden"} ${recolhida ? "lg:hidden" : "lg:flex"}`;
  const expandida = largo ? !recolhida : aberta;
  const rotuloBotao = expandida ? t.esconderLateral : t.mostrarLateral;

  return (
    <div className="flex min-h-dvh">
      {saltar}
      {aberta && (
        <div aria-hidden onClick={() => setAberta(false)} className="fixed inset-0 z-30 bg-texto/40 lg:hidden" />
      )}
      <aside id="lateral"
        className={`${visivel} fixed inset-y-0 left-0 z-40 w-72 max-w-[85vw] flex-col gap-1 overflow-y-auto border-r border-linha bg-superficie px-3 py-3 lg:sticky lg:top-0 lg:z-auto lg:h-dvh lg:w-64 lg:shrink-0`}>
        <div className="px-2 pb-2">
          <Logo lang={lang} rotulo={t.hub} />
        </div>
        <div className="flex items-center gap-3 border-t border-linha px-2 pt-4 pb-2">
          <span aria-hidden className={`grid size-9 place-items-center rounded-lg ${cor.fundo} ${cor.texto}`}>
            <IconeModulo size={20} strokeWidth={TRACO} />
          </span>
          <span className="font-titulo text-xl font-bold">{t.modulos[modulo.id]}</span>
        </div>
        <Link href={`/${lang}${CAMINHO_HUB}`}
          className="flex min-h-11 items-center gap-3 rounded-lg px-3 text-sm text-texto-2 hover:bg-superficie-2 hover:text-texto">
          <ChevronLeft aria-hidden size={18} strokeWidth={TRACO} />{t.voltarHub}
        </Link>
        <nav aria-label={t.modulos[modulo.id]} className="mt-2 flex flex-col gap-0.5 border-t border-linha pt-3">
          {modulo.paginas.map((p) => {
            const Icone = ICONE_PAGINA[p.id];
            const ativa = p.id === atual.id;
            if (p.caminho === null) {
              return (
                <span key={p.id} className="flex min-h-11 items-center gap-3 px-3 text-texto-3">
                  <Icone aria-hidden size={18} strokeWidth={TRACO} />
                  <span className="flex-1">{t.paginas[p.id]}</span>
                  <span className="rounded-full border border-linha px-2 text-xs">{t.emBreve}</span>
                </span>
              );
            }
            return (
              <Link key={p.id} href={`/${lang}${p.caminho}`} aria-current={ativa ? "page" : undefined}
                className={`flex min-h-11 items-center gap-3 rounded-lg px-3 ${
                  ativa ? "bg-botao font-semibold text-white" : "text-texto-2 hover:bg-superficie-2 hover:text-texto"
                }`}>
                <Icone aria-hidden size={18} strokeWidth={TRACO} />{t.paginas[p.id]}
              </Link>
            );
          })}
        </nav>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col" inert={aberta && !largo}>
        <header className="flex items-center justify-between gap-3 border-b border-linha bg-superficie px-4 py-2 sm:px-6">
          <button type="button" onClick={alternar} aria-controls="lateral" aria-expanded={expandida}
            aria-label={rotuloBotao} title={rotuloBotao}
            className="grid min-h-11 min-w-11 cursor-pointer place-items-center rounded-lg border border-linha text-texto-2 hover:border-linha-forte hover:text-texto">
            <PanelLeft aria-hidden size={20} strokeWidth={TRACO} />
          </button>
          <span className="mr-auto font-titulo text-lg font-bold lg:hidden">{t.modulos[modulo.id]}</span>
          <div className="flex items-center gap-2">{direita}</div>
        </header>
        <main id="conteudo" className="flex flex-1 flex-col px-4 py-8 sm:px-8">{children}</main>
      </div>
    </div>
  );
}
