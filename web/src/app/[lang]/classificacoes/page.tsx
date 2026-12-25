import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { hasLocale, HTML_LANG, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { NIVEIS, nivelValido } from "@/lib/licenca";
import { CONDICOES_PUBLICAS, JOGOS, lerClassificacao, NOME_JOGO } from "@/lib/pagina-publica";
import { rotuloCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { supabaseServidor } from "@/lib/supabase";
import { tempoVolta } from "@/lib/tempos";

// Classificações (passo 4.5, PLANO §4.12): a melhor volta de cada piloto que escolheu
// mostrá-la, por jogo, carro, pista e condição (F1 e F2 nunca na mesma tabela). Os tempos vêm
// da app do piloto; o servidor só tira as voltas que falham a verificação de plausibilidade
// (4.5, migração 20261220040000).
type Linha = { posicao: number; nome_publico: string; condicao: string | null;
  tempo_ms: number; nivel: string | null; em: string | null };

export async function generateMetadata({ params }: PageProps<"/[lang]/classificacoes">): Promise<Metadata> {
  const { lang } = await params;
  if (!hasLocale(lang)) return {};
  const d = await getDictionary(lang);
  return { title: d.publico.classificacoes.titulo, description: d.publico.classificacoes.intro };
}

export default async function Classificacoes({ params, searchParams }: PageProps<"/[lang]/classificacoes">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.publico.classificacoes;
  const f = lerClassificacao(await searchParams);
  const supabase = await supabaseServidor();
  // Os carros com classificação. Sem a migração 20261220056000 a função não existe (PGRST202): as
  // chamadas ficam como antes (sem `p_carro`) e a página não diz de que carro é a tabela.
  const carros = supabase ? await supabase.rpc("carros_classificacao", { p_jogo: f.jogo }) : null;
  const comCarros = carros?.error?.code !== "PGRST202";
  const doCarro = comCarros ? { p_carro: f.carro } : {};
  const listaCarros = [...new Set(["f1", f.carro, ...((carros?.data ?? []) as { carro: string }[]).map((c) => c.carro)])];
  const pistas = supabase ? await supabase.rpc("pistas_classificacao", { p_jogo: f.jogo, ...doCarro }) : null;
  const listaPistas = ((pistas?.data ?? []) as { pista: string; pilotos: number }[]);
  const pista = f.pista && listaPistas.some((p) => p.pista === f.pista) ? f.pista : null;
  const tabela = supabase && pista
    ? await supabase.rpc("classificacao", { p_jogo: f.jogo, p_pista: pista, p_condicao: f.condicao, p_limite: 100, ...doCarro,
      // Só com nível escolhido: sem ele, a chamada funciona também com a função antiga.
      ...(f.nivel ? { p_nivel: f.nivel } : {}) })
    : null;
  const linhas = (tabela?.data ?? []) as Linha[];
  const falhou = !supabase || (comCarros && !!carros?.error) || !!pistas?.error || !!tabela?.error;
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const niveis = d.conta.licenca.niveis as Record<string, string>;
  const sep = SEP_DECIMAL[lang];
  const nomePista = (v: string) => rotuloPista(v, d.conta.sessoes.pistaId, lang, f.jogo);
  const data = (v: string) => new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeZone: "UTC" }).format(new Date(`${v}T00:00:00Z`));
  const campo = "min-h-11 rounded-lg border border-linha-forte bg-fundo px-3";
  return (
    <main className="mx-auto flex w-full max-w-6xl flex-col gap-5 p-6">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
      <p className="text-texto-2">{t.intro}</p>
      <p className="text-sm text-texto-3">{d.publico.verificacaoSimples}</p>
      <form method="get" className="flex flex-wrap items-end gap-3">
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.jogo}</span>
          <select name="jogo" defaultValue={f.jogo} className={campo}>
            {JOGOS.map((j) => <option key={j} value={j}>{NOME_JOGO[j]}</option>)}
          </select>
        </label>
        {comCarros && (
          <label className="flex flex-col gap-1">
            <span className="text-sm text-texto-3">{t.carro}</span>
            <select name="carro" defaultValue={f.carro} className={campo}>
              {listaCarros.map((c) => <option key={c} value={c}>{rotuloCarro(c, lang, f.jogo)}</option>)}
            </select>
          </label>
        )}
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.pista}</span>
          <select name="pista" defaultValue={pista ?? ""} className={campo}>
            <option value="">{t.escolher}</option>
            {listaPistas
              .map((p) => ({ ...p, nome: nomePista(p.pista) }))
              .sort((a, b) => a.nome.localeCompare(b.nome, HTML_LANG[lang]))
              .map((p) => <option key={p.pista} value={p.pista}>{p.nome} ({p.pilotos})</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.condicao}</span>
          <select name="condicao" defaultValue={f.condicao ?? ""} className={campo}>
            <option value="">{t.todas}</option>
            {CONDICOES_PUBLICAS.map((c) => <option key={c} value={c}>{condicoes[c]}</option>)}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          <span className="text-sm text-texto-3">{t.nivel}</span>
          <select name="nivel" defaultValue={f.nivel ?? ""} className={campo}>
            <option value="">{t.todosNiveis}</option>
            {NIVEIS.map((n) => <option key={n} value={n}>{niveis[n]}</option>)}
          </select>
        </label>
        <button type="submit" className="min-h-11 cursor-pointer rounded-lg bg-botao px-4 text-white">{t.ver}</button>
      </form>
      {f.nivel && <p className="text-sm text-texto-3">{t.soQuemMostra}</p>}
      {falhou ? (
        <p role="alert" className="text-vermelho-dado">{d.conta.indisponivel}</p>
      ) : listaPistas.length === 0 ? (
        <p className="text-texto-2">{t.semPistas}</p>
      ) : !pista ? (
        <p className="text-texto-2">{t.escolhaPista}</p>
      ) : linhas.length === 0 ? (
        <p className="text-texto-2">{t.vazio}</p>
      ) : (
        <div className="overflow-x-auto rounded-cartao border border-linha bg-superficie p-4 shadow-cartao" tabIndex={0} role="region" aria-labelledby="titulo">
          <table className="w-full text-left text-sm">
            <caption className="p-2 text-left font-titulo text-xl font-bold">{nomePista(pista)} · {NOME_JOGO[f.jogo]}{comCarros && ` · ${rotuloCarro(f.carro, lang, f.jogo)}`}</caption>
            <thead>
              <tr className="border-b border-linha-forte">
                <th scope="col" className="p-2 text-right">{t.posicao}</th>
                <th scope="col" className="p-2">{t.piloto}</th>
                <th scope="col" className="p-2">{t.condicao}</th>
                <th scope="col" className="p-2 text-right">{t.tempo}</th>
                <th scope="col" className="p-2">{t.nivel}</th>
                <th scope="col" className="p-2">{t.data}</th>
              </tr>
            </thead>
            <tbody>
              {linhas.map((l) => (
                <tr key={l.nome_publico} className="border-b border-linha">
                  <td className="p-2 text-right tabular-nums">{l.posicao}</td>
                  <th scope="row" className="p-2 font-normal">
                    <Link href={`/${lang}/piloto/${encodeURIComponent(l.nome_publico)}`} className="underline">{l.nome_publico}</Link>
                  </th>
                  <td className="p-2">{l.condicao ? condicoes[l.condicao] ?? l.condicao : "—"}</td>
                  <td className="p-2 text-right tabular-nums">{tempoVolta(l.tempo_ms, sep)}</td>
                  <td className="p-2">{l.nivel ? niveis[nivelValido(l.nivel)] : "—"}</td>
                  <td className="p-2">{l.em ? data(l.em) : "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <p><Link href={`/${lang}/biblioteca`} className="inline-flex min-h-11 items-center underline">{t.biblioteca}</Link></p>
    </main>
  );
}
