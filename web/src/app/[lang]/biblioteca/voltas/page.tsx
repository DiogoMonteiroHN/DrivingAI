import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { condicaoDaSessao } from "@/lib/biblioteca";
import { exigirConta } from "@/lib/conta";
import { rotuloCarro } from "@/lib/carros";
import { pistasF1, rotuloPista } from "@/lib/pistas";
import { tempoVolta } from "@/lib/tempos";
import type { VoltaAberta } from "@/lib/voltas-abertas-dados";

const JOGOS = ["f1-25", "iracing", "acc", "lmu"] as const;
const NOMES_JOGOS: Record<(typeof JOGOS)[number], string> = { "f1-25": "F1 25", iracing: "iRacing", acc: "ACC", lmu: "Le Mans Ultimate" };

// Voltas abertas para estudar (2.8, PLANO §4.12): só para quem tem sessão. O autor só pelo
// nome público; nunca ids de conta nem de sessão (vêm de `voltas_abertas`).
export async function generateMetadata({ params }: PageProps<"/[lang]/biblioteca/voltas">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const d = await getDictionary(lang);
  return { title: d.biblioteca.voltas.titulo, description: d.biblioteca.voltas.intro };
}

export default async function VoltasAbertas({ params, searchParams }: PageProps<"/[lang]/biblioteca/voltas">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const q = await searchParams;
  const d = await getDictionary(lang);
  const t = d.biblioteca.voltas;
  const jogo = JOGOS.find((j) => j === q.jogo) ?? "f1-25";
  // A lista de pistas com nome só existe para o F1 25; nos outros jogos não há filtro de pista.
  const pista = jogo === "f1-25" && typeof q.pista === "string" && /^\d{1,3}$/.test(q.pista) ? `pista:${Number(q.pista)}` : null;
  const aqui = `/${lang}/biblioteca/voltas?jogo=${jogo}${pista ? `&pista=${pista.slice(6)}` : ""}`;
  const conta = await exigirConta(lang, aqui);
  const { data, error } = conta
    ? await conta.supabase.rpc("voltas_abertas", { p_jogo: jogo, p_pista: pista, p_limite: 50 })
    : { data: null, error: true };
  const voltas = (data ?? []) as VoltaAberta[];
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const sep = SEP_DECIMAL[lang];
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  return (
    <main className="mx-auto flex w-full max-w-5xl flex-col gap-5 p-6">
      <Link href={`/${lang}/biblioteca`} className="w-fit underline">{t.voltarBiblioteca}</Link>
      <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-texto-2">{t.intro}</p>
      <form method="get" className="flex flex-wrap items-end gap-3">
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.jogo}</span>
          <select name="jogo" defaultValue={jogo} className={campo}>
            {JOGOS.map((j) => <option key={j} value={j}>{NOMES_JOGOS[j]}</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{d.biblioteca.pista}</span>
          <select name="pista" defaultValue={pista ? pista.slice(6) : ""} className={campo}>
            <option value="">{d.biblioteca.todas}</option>
            {pistasF1(lang).map((p) => <option key={p.id} value={p.id}>{p.nome}</option>)}
          </select>
        </label>
        <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">{d.biblioteca.filtrar}</button>
      </form>
      {error ? <p role="alert" className="text-vermelho-dado">{d.conta.indisponivel}</p>
        : voltas.length === 0 ? <p className="text-texto-2">{t.vazio}</p> : (
          <div className="relative overflow-x-auto rounded-cartao border border-linha bg-superficie p-4 shadow-cartao" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">{d.biblioteca.pista}</th>
                  <th scope="col" className="p-2">{t.carro}</th>
                  <th scope="col" className="p-2">{d.biblioteca.condicao}</th>
                  <th scope="col" className="p-2 text-right">{d.biblioteca.tempo}</th>
                  <th scope="col" className="p-2">{d.biblioteca.autor}</th>
                  <th scope="col" className="p-2"><span className="sr-only">{t.comparar}</span></th>
                </tr>
              </thead>
              <tbody>
                {voltas.map((v) => {
                  const c = condicaoDaSessao({ inicio: v.condicao });
                  return (
                    <tr key={v.id} className="border-b border-linha">
                      <th scope="row" className="p-2 font-normal">{rotuloPista(v.pista, d.conta.sessoes.pistaId, lang, v.jogo)}</th>
                      <td className="p-2">{rotuloCarro(v.carro, lang, v.jogo)}</td>
                      <td className="p-2">{c ? condicoes[c] ?? c : "—"}</td>
                      <td className="p-2 text-right tabular-nums">{tempoVolta(v.tempo_ms, sep)}</td>
                      <td className="p-2">{v.minha ? t.tua.replace("{autor}", v.autor) : v.autor}</td>
                      <td className="p-2"><Link href={`/${lang}/biblioteca/voltas/${v.id}`} className="underline">{t.comparar}</Link></td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      <p className="text-sm text-texto-3">{t.nota}</p>
    </main>
  );
}
