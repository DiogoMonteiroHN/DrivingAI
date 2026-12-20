import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { CONDICOES, lerFiltros, ORDENS, TIPOS } from "@/lib/biblioteca";
import { pistasF1, rotuloPista } from "@/lib/pistas";
import { supabaseServidor } from "@/lib/supabase";
import { tempoVolta } from "@/lib/tempos";

// Biblioteca de setups da comunidade (passo 2.8, PLANO §4.12): página pública, sem conta.
// O autor aparece só pelo nome público; o tempo vem sempre da volta ligada.
type Linha = {
  id: string; autor: string; pista: string; condicao: string; temperatura_pista: number | null;
  tipo: string; tempo_ms: number | null; avaliacao_media: number | string; avaliacoes: number; copias: number;
};

export async function generateMetadata({ params }: PageProps<"/[lang]/biblioteca">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const d = await getDictionary(lang);
  return { title: d.biblioteca.titulo, description: d.biblioteca.intro };
}

export default async function Biblioteca({ params, searchParams }: PageProps<"/[lang]/biblioteca">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.biblioteca;
  const q = await searchParams;
  const f = lerFiltros(q);
  const supabase = await supabaseServidor();
  const { data, error } = supabase
    ? await supabase.rpc("biblioteca_setups", {
      p_jogo: "f1-25", p_pista: f.pista, p_condicao: f.condicao, p_tipo: f.tipo, p_ordem: f.ordem, p_limite: 50,
    })
    : { data: null, error: true };
  const linhas = (data ?? []) as Linha[];
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const sep = SEP_DECIMAL[lang];
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  const pistaAtual = f.pista ? f.pista.slice("pista:".length) : "";
  return (
    <main className="mx-auto flex w-full max-w-6xl flex-col gap-5 p-6">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-texto-2">{t.intro}</p>
      {q.retirado === "1" && <p role="status" className="text-verde">{t.retirado}</p>}
      <form method="get" className="flex flex-wrap items-end gap-3">
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.pista}</span>
          <select name="pista" defaultValue={pistaAtual} className={campo}>
            <option value="">{t.todas}</option>
            {pistasF1(lang).map((p) => <option key={p.id} value={p.id}>{p.nome}</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.condicao}</span>
          <select name="condicao" defaultValue={f.condicao ?? ""} className={campo}>
            <option value="">{t.todas}</option>
            {CONDICOES.map((c) => <option key={c} value={c}>{condicoes[c]}</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.tipo}</span>
          <select name="tipo" defaultValue={f.tipo ?? ""} className={campo}>
            <option value="">{t.todas}</option>
            {TIPOS.map((c) => <option key={c} value={c}>{t.tipos[c]}</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.ordem}</span>
          <select name="ordem" defaultValue={f.ordem} className={campo}>
            {ORDENS.map((o) => <option key={o} value={o}>{t.ordens[o]}</option>)}
          </select>
        </label>
        <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">{t.filtrar}</button>
      </form>
      {error && <p role="alert" className="text-vermelho-dado">{d.conta.indisponivel}</p>}
      {error ? null : linhas.length === 0 ? (
        <p className="text-texto-2">{t.vazio}</p>
      ) : (
        <div className="overflow-x-auto rounded-cartao border border-linha bg-superficie p-4 shadow-cartao" tabIndex={0} role="region" aria-labelledby="titulo">
          <table className="w-full text-left text-sm">
            <thead>
              <tr className="border-b border-linha-forte">
                <th scope="col" className="p-2">{t.pista}</th>
                <th scope="col" className="p-2">{t.condicao}</th>
                <th scope="col" className="p-2">{t.tipo}</th>
                <th scope="col" className="p-2 text-right">{t.tempo}</th>
                <th scope="col" className="p-2">{t.autor}</th>
                <th scope="col" className="p-2 text-right">{t.avaliacao}</th>
                <th scope="col" className="p-2 text-right">{t.copias}</th>
              </tr>
            </thead>
            <tbody>
              {linhas.map((l) => (
                <tr key={l.id} className="border-b border-linha">
                  <th scope="row" className="p-2 font-normal">
                    <Link href={`/${lang}/biblioteca/${l.id}`} className="underline">{rotuloPista(l.pista, d.conta.sessoes.pistaId, lang)}</Link>
                  </th>
                  <td className="p-2">{condicoes[l.condicao] ?? l.condicao}</td>
                  <td className="p-2">{t.tipos[l.tipo as keyof typeof t.tipos] ?? l.tipo}</td>
                  <td className="p-2 text-right tabular-nums">{l.tempo_ms ? tempoVolta(l.tempo_ms, sep) : t.semTempo}</td>
                  <td className="p-2">{l.autor}</td>
                  <td className="p-2 text-right tabular-nums">
                    {l.avaliacoes > 0 ? Number(l.avaliacao_media).toFixed(1).replace(".", sep) : "—"}
                  </td>
                  <td className="p-2 text-right tabular-nums">{l.copias}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </main>
  );
}
