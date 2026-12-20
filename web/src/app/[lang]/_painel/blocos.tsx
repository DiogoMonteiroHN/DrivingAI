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

export function CartaoResumo({ icone: Icone, cor, rotulo, valor }: {
  icone: LucideIcon; cor: CorModulo; rotulo: string; valor: string;
}) {
  const c = COR_MODULO[cor];
  return (
    <div className="flex items-center gap-4 rounded-cartao border border-linha bg-superficie p-3 shadow-cartao sm:p-4">
      <span aria-hidden className={`hidden size-11 shrink-0 sm:grid place-items-center rounded-full ${c.fundo} ${c.texto}`}>
        <Icone size={22} strokeWidth={TRACO} />
      </span>
      <div className="flex min-w-0 flex-col">
        <dt className="text-xs text-texto-3 sm:text-sm">{rotulo}</dt>
        <dd className="font-titulo text-2xl leading-tight font-bold tabular-nums sm:text-3xl">{valor}</dd>
      </div>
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
                s.atual ? "bg-superficie font-semibold text-texto shadow-cartao" : "text-texto-2 hover:text-texto"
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
  return (
    <section aria-labelledby={titulo ? idTitulo : undefined}
      className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5">
      {titulo && <h2 id={idTitulo} className="font-titulo text-2xl font-bold">{titulo}</h2>}
      {children}
    </section>
  );
}
