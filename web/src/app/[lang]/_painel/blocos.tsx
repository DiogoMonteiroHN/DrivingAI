import Link from "next/link";
import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import type { CorModulo } from "@/lib/modulos";
import { COR_MODULO, TRACO } from "./icones";

// Peças das páginas dos módulos (decisão do Diogo, 20/12): cartões de resumo em cima,
// separadores e cartões de conteúdo. Cantos de 12 px e sombra leve só aqui (skill design-web).

/** Linha de cartões de resumo: ícone num círculo suave, rótulo pequeno, valor grande. */
export function Resumo({ children }: { children: ReactNode }) {
  return <dl className="grid grid-cols-3 gap-2 sm:gap-4">{children}</dl>;
}

export function CartaoResumo({ icone: Icone, cor, rotulo, valor, valorNaCor = false }: {
  icone: LucideIcon; cor: CorModulo; rotulo: string; valor: string;
  /** Valor na cor do cartão (ex.: roxo = melhor volta). Só em números grandes (BRAND-BOOK §4.4). */
  valorNaCor?: boolean;
}) {
  const c = COR_MODULO[cor];
  return (
    // Só <dt> e <dd> dentro do <div> do <dl> (HTML válido); o ícone vai no <dt>, escondido.
    <div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-4 rounded-cartao border border-linha bg-superficie p-3 shadow-cartao sm:p-4">
      <dt className="contents">
        <span aria-hidden className={`row-span-2 hidden size-11 shrink-0 place-items-center rounded-full sm:grid ${c.fundo} ${c.texto}`}>
          <Icone size={22} strokeWidth={TRACO} />
        </span>
        <span className="col-span-2 text-xs text-texto-3 sm:col-span-1 sm:col-start-2 sm:text-sm">{rotulo}</span>
      </dt>
      <dd className={`col-span-2 font-titulo text-2xl leading-tight font-bold tabular-nums sm:col-span-1 sm:col-start-2 sm:text-3xl ${valorNaCor ? c.texto : ""}`}>{valor}</dd>
    </div>
  );
}

/** Separadores feitos de links (o estado fica no endereço: dá para partilhar e voltar atrás). */
export function Separadores({ rotulo, itens }: {
  rotulo: string; itens: { href: string; texto: string; atual: boolean }[];
}) {
  return (
    <nav aria-label={rotulo} className="w-fit max-w-full overflow-x-auto">
      <ul className="flex gap-1 rounded-cartao bg-superficie-2 p-1">
        {itens.map((s) => (
          <li key={s.href}>
            <Link href={s.href} aria-current={s.atual ? "page" : undefined} scroll={false}
              className={`flex min-h-11 items-center rounded-lg px-4 text-sm whitespace-nowrap ${
                s.atual ? "border border-linha-forte bg-superficie font-semibold text-texto shadow-cartao" : "border border-transparent text-texto-2 hover:text-texto"
              }`}>
              {s.texto}
            </Link>
          </li>
        ))}
      </ul>
    </nav>
  );
}

/** Cartão de conteúdo (tabelas, listas). */
export function Cartao({ titulo, idTitulo, children }: { titulo?: string; idTitulo?: string; children: ReactNode }) {
  const css = "flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5";
  if (!titulo) return <div className={css}>{children}</div>;
  return (
    <section aria-labelledby={idTitulo} className={css}>
      <h2 id={idTitulo} className="font-titulo text-2xl font-bold">{titulo}</h2>
      {children}
    </section>
  );
}
