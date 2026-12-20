"use client";

import Link from "next/link";
import { useEffect, useId, useRef, useState } from "react";
import { Search } from "lucide-react";
import type { Locale } from "@/i18n/config";
import { type IdModulo, MODULOS, entradaDoModulo } from "@/lib/modulos";
import { COR_MODULO, ICONE_MODULO, ICONE_PAGINA, TRACO } from "../_painel/icones";

type Textos = {
  procurar: string; procurarRotulo: string; resultadosUm: string; resultadosN: string; atalho: string; semResultados: string; emBreve: string;
  grupoPiloto: string; grupoAdmin: string;
  modulos: Record<string, string>; paginas: Record<string, string>;
};

/** Sem acentos nem maiúsculas, para "licenca" encontrar "Licença". */
const simples = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLocaleLowerCase();

/** Hub: pesquisa (tecla "/") e a grelha de módulos. Com texto na pesquisa, mostra as
 *  páginas que encaixam (de todos os módulos visíveis). */
export function GrelhaHub({ lang, superAdmin, novidades = {}, t }: {
  lang: Locale; superAdmin: boolean; novidades?: Partial<Record<IdModulo, number>>; t: Textos;
}) {
  const [q, setQ] = useState("");
  const campo = useRef<HTMLInputElement>(null);
  const idAjuda = useId();

  useEffect(() => {
    const tecla = (e: KeyboardEvent) => {
      if (e.key !== "/" || e.ctrlKey || e.metaKey || e.altKey) return;
      const alvo = e.target as HTMLElement | null;
      if (alvo && (alvo.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(alvo.tagName))) return;
      e.preventDefault();
      campo.current?.focus();
    };
    document.addEventListener("keydown", tecla);
    return () => document.removeEventListener("keydown", tecla);
  }, []);

  const modulos = MODULOS.filter((m) => !m.soAdmin || superAdmin);
  const piloto = modulos.filter((m) => !m.soAdmin);
  const admin = modulos.filter((m) => m.soAdmin);

  const termo = simples(q.trim());
  const resultados = !termo
    ? null
    : modulos.flatMap((m) =>
        m.paginas
          .filter((p) => simples(`${t.paginas[p.id]} ${t.modulos[m.id]}`).includes(termo))
          .map((p) => ({ modulo: m, pagina: p })),
      );

  const quadrado = (m: (typeof MODULOS)[number]) => {
    const Icone = ICONE_MODULO[m.id];
    const cor = COR_MODULO[m.cor];
    const href = entradaDoModulo(m);
    const novos = novidades[m.id] ?? 0;
    if (!href) return null;
    return (
      <li key={m.id}>
        <Link href={`/${lang}${href}`}
          className="group relative flex min-h-36 flex-col items-center justify-center gap-3 rounded-cartao border border-linha bg-superficie p-4 text-center shadow-cartao transition-[border-color,translate] duration-150 hover:-translate-y-px hover:border-linha-forte">
          <span aria-hidden className={`grid size-13 place-items-center rounded-2xl ${cor.fundo} ${cor.texto}`}>
            <Icone size={26} strokeWidth={TRACO} />
          </span>
          <span className="font-semibold">{t.modulos[m.id]}</span>
          {novos > 0 && (
            <span className="absolute top-2.5 right-2.5 min-w-6 rounded-full bg-botao px-1.5 text-center text-xs leading-6 font-semibold text-white">
              {novos > 99 ? "99+" : novos}
            </span>
          )}
        </Link>
      </li>
    );
  };

  const grelha = "grid grid-cols-2 gap-3 sm:grid-cols-3 sm:gap-4 lg:grid-cols-5";

  return (
    <div className="flex flex-col gap-10">
      <div className="flex flex-col items-center gap-2">
        <label className="flex min-h-13 w-full max-w-2xl items-center gap-3 rounded-cartao border border-linha-forte bg-superficie px-4 focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-texto">
          <Search aria-hidden size={20} strokeWidth={TRACO} className="shrink-0 text-texto-3" />
          <span className="sr-only">{t.procurarRotulo}</span>
          <input ref={campo} type="search" value={q} onChange={(e) => setQ(e.target.value)}
            placeholder={t.procurar} aria-describedby={idAjuda} autoComplete="off"
            className="min-w-0 flex-1 bg-transparent py-3 text-texto outline-none placeholder:text-texto-3 focus-visible:outline-none" />
          <kbd aria-hidden className="hidden rounded-md border border-linha-forte bg-superficie-2 px-2 text-xs leading-6 text-texto-2 sm:block">/</kbd>
        </label>
        <p id={idAjuda} className="sr-only">{t.atalho}</p>
        {/* Sempre no DOM, para os leitores de ecrã anunciarem quantos resultados há. */}
        <p aria-live="polite" className="sr-only">
          {resultados === null ? "" : resultados.length === 0 ? t.semResultados.replace("{q}", q.trim())
            : resultados.length === 1 ? t.resultadosUm : t.resultadosN.replace("{n}", String(resultados.length))}
        </p>
      </div>

      {resultados ? (
        <section className="mx-auto w-full max-w-2xl">
          {resultados.length === 0 ? (
            <p className="text-center text-texto-2">{t.semResultados.replace("{q}", q.trim())}</p>
          ) : (
            <ul className="flex flex-col divide-y divide-linha rounded-cartao border border-linha bg-superficie">
              {resultados.map(({ modulo, pagina }) => {
                const Icone = ICONE_PAGINA[pagina.id];
                const cor = COR_MODULO[modulo.cor];
                const conteudo = (
                  <>
                    <span aria-hidden className={`grid size-9 place-items-center rounded-lg ${cor.fundo} ${cor.texto}`}>
                      <Icone size={18} strokeWidth={TRACO} />
                    </span>
                    <span className="flex flex-1 flex-col">
                      <span className="font-medium">{t.paginas[pagina.id]}</span>
                      <span className="text-sm text-texto-3">{t.modulos[modulo.id]}</span>
                    </span>
                  </>
                );
                return (
                  <li key={`${modulo.id}-${pagina.id}`}>
                    {pagina.caminho ? (
                      <Link href={`/${lang}${pagina.caminho}`} className="flex min-h-14 items-center gap-3 px-4 py-2 hover:bg-superficie-2">{conteudo}</Link>
                    ) : (
                      <span className="flex min-h-14 items-center gap-3 px-4 py-2 text-texto-3">
                        {conteudo}
                        <span className="rounded-full border border-linha px-2 text-xs">{t.emBreve}</span>
                      </span>
                    )}
                  </li>
                );
              })}
            </ul>
          )}
        </section>
      ) : (
        <>
          <section aria-labelledby="hub-piloto" className="flex flex-col gap-4">
            <h2 id="hub-piloto" className="text-xs font-semibold tracking-[0.12em] text-texto-3 uppercase">{t.grupoPiloto}</h2>
            <ul className={grelha}>{piloto.map(quadrado)}</ul>
          </section>
          {admin.length > 0 && (
            <section aria-labelledby="hub-admin" className="flex flex-col gap-4 border-t border-linha pt-8">
              <h2 id="hub-admin" className="text-xs font-semibold tracking-[0.12em] text-texto-3 uppercase">{t.grupoAdmin}</h2>
              <ul className={grelha}>{admin.map(quadrado)}</ul>
            </section>
          )}
        </>
      )}
    </div>
  );
}
