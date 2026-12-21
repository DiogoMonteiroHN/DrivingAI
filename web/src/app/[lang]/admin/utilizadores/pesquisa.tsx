"use client";

import Link from "next/link";
import { useActionState } from "react";
import type { Dictionary } from "@/i18n/dictionaries";
import { MAX_TERMO, MIN_TERMO } from "@/lib/admin-paises-utilizadores";
import { pesquisar, type EstadoPesquisa } from "./acoes";

type T = Dictionary["admin"]["utilizadores"];

export function Pesquisa({ lang, loc, t }: { lang: string; loc: string; t: T }) {
  const [estado, acao, aCorrer] = useActionState<EstadoPesquisa, FormData>(pesquisar, { resultados: null });
  const dia = new Intl.DateTimeFormat(loc, { dateStyle: "short" });
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  return (
    <div className="flex flex-col gap-4">
      <form action={acao} className="flex flex-wrap items-end gap-2">
        <label className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="text-sm text-texto-3">{t.termo}</span>
          <input name="termo" type="search" required minLength={MIN_TERMO} maxLength={MAX_TERMO}
            autoComplete="off" spellCheck={false} className={campo} />
        </label>
        <button type="submit" disabled={aCorrer}
          className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 font-semibold text-white disabled:opacity-60">
          {aCorrer ? t.aPesquisar : t.pesquisar}
        </button>
      </form>
      {estado.erro && <p role="alert" className="text-vermelho-dado">{t.erros[estado.erro]}</p>}
      {estado.resultados && (
        <section aria-labelledby="resultados" aria-live="polite" className="flex flex-col gap-2">
          <h2 id="resultados" className="font-titulo text-2xl font-bold">{t.resultados}</h2>
          {estado.resultados.length === 0 ? (
            <p className="text-texto-2">{t.semResultados}</p>
          ) : (
            <ul className="flex flex-col divide-y divide-linha rounded-cartao border border-linha bg-superficie px-4">
              {estado.resultados.map((r) => (
                <li key={r.id} className="flex flex-wrap items-center justify-between gap-2 py-3">
                  <div className="flex min-w-0 flex-col">
                    <span className="font-semibold">{r.nome_publico}</span>
                    <span className="break-all text-sm text-texto-3">
                      {r.email ?? "—"} · {t.planos[r.plano as keyof typeof t.planos] ?? r.plano}
                      {" "}· {t.colunas.registo} {dia.format(new Date(r.criado_em))}
                    </span>
                  </div>
                  <Link prefetch={false} href={`/${lang}/admin/utilizadores?id=${r.id}`}
                    className="inline-flex min-h-11 items-center underline"
                    aria-label={t.abrir.replace("{nome}", r.nome_publico)}>
                    {t.abrirCurto}
                  </Link>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </div>
  );
}
