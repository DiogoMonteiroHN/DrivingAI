"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { escolherCookies } from "./cookies-acoes";

type Textos = { texto: string; aceitar: string; recusar: string; politica: string; rotulo: string };

/** Banner de consentimento: só aparece quando há pixels configurados e o visitante ainda não
 *  escolheu. Aceitar e recusar têm o mesmo peso; nada carrega antes de aceitar. */
export function BannerCookies({ lang, t, mostrados }: { lang: string; t: Textos; mostrados: string }) {
  const caminho = usePathname();
  const botao = "min-h-11 flex-1 cursor-pointer rounded-lg border border-linha-forte bg-fundo px-4 font-semibold sm:flex-none";
  return (
    <section aria-label={t.rotulo} className="fixed inset-x-0 bottom-0 z-50 border-t border-linha-forte bg-superficie p-4 shadow-lg">
      <div className="mx-auto flex max-w-5xl flex-col gap-3 sm:flex-row sm:items-center">
        <p className="flex-1 text-sm">
          {t.texto} <Link href={`/${lang}/cookies`} className="underline">{t.politica}</Link>
        </p>
        <form action={escolherCookies} className="flex gap-2">
          <input type="hidden" name="lang" value={lang} />
          <input type="hidden" name="voltar" value={caminho} />
          <input type="hidden" name="mostrados" value={mostrados} />
          <button type="submit" name="escolha" value="recusado" className={botao}>{t.recusar}</button>
          <button type="submit" name="escolha" value="aceito" className={botao}>{t.aceitar}</button>
        </form>
      </div>
    </section>
  );
}
