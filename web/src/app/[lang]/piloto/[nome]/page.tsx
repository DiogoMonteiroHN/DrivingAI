import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { cache } from "react";
import { hasLocale, HTML_LANG, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { caminhoCartao, nomeDoEndereco } from "@/lib/cartao";
import { NOME_JOGO, type Jogo } from "@/lib/pagina-publica";
import { nomeCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { supabaseServidor } from "@/lib/supabase";
import { deltaMs, tempoVolta } from "@/lib/tempos";

// Página pública do piloto (passo 4.5, PLANO §4.12): privada por defeito; mostra só o que o
// piloto ligou nas definições. Nunca a idade, a morada (só o país, se quiser) ou o e-mail.
type Piloto = { nome_publico: string; pais: string | null; licenca: boolean; melhor_volta: boolean;
  ultima_volta: boolean; datas: boolean; setups: number };
type Volta = { jogo: string; pista: string; condicao: string | null; melhor_ms: number | null;
  melhor_em: string | null; ultima_ms: number | null; ultima_em: string | null; carro?: string };
type Evolucao = { jogo: string; pista: string; condicao: string | null; antes_ms: number; mes_ms: number; carro?: string };
// `carro` só com a migração 20261220056000 (uma linha por carro).
type Setup = { id: string; jogo: string; carro: string; pista: string; condicao: string; tipo: string; tempo_ms: number | null };

const lerPiloto = cache(async (doEndereco: string) => {
  const nome = nomeDoEndereco(doEndereco);
  const supabase = nome ? await supabaseServidor() : null;
  if (!nome || !supabase) return null;
  const { data, error } = await supabase.rpc("piloto_publico", { p_nome: nome });
  if (error || !Array.isArray(data) || data.length !== 1) return null;
  return { supabase, nome, p: data[0] as Piloto };
});

export async function generateMetadata({ params }: PageProps<"/[lang]/piloto/[nome]">): Promise<Metadata> {
  const { lang, nome } = await params;
  if (!hasLocale(lang)) return {};
  const d = await getDictionary(lang);
  const r = await lerPiloto(nome);
  if (!r) return { title: d.publico.piloto.privada, robots: { index: false, follow: false } };
  // Fora dos motores de busca: partilhar o link não é o mesmo que aparecer numa pesquisa pelo
  // nome (decidido pelo Claude, 20/12; o Diogo pode mudar).
  return { title: r.p.nome_publico, description: d.publico.piloto.descricao.replace("{nome}", r.p.nome_publico),
    robots: { index: false, follow: true } };
}

export default async function PaginaPiloto({ params }: PageProps<"/[lang]/piloto/[nome]">) {
  const { lang, nome } = await params;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const t = d.publico.piloto;
  const r = await lerPiloto(nome);
  if (!r) {
    return (
      <main className="mx-auto flex w-full max-w-2xl flex-col gap-4 p-6">
        <h1 className="font-titulo text-3xl font-bold">{t.privada}</h1>
        <Link href={`/${lang}`} className="underline">{d.cartao.cta}</Link>
      </main>
    );
  }
  const { p, supabase } = r;
  const [voltas, setups, evolucao] = await Promise.all([
    p.melhor_volta || p.ultima_volta ? supabase.rpc("voltas_piloto", { p_nome: r.nome }) : Promise.resolve({ data: [], error: null }),
    p.setups > 0 ? supabase.rpc("setups_piloto", { p_nome: r.nome }) : Promise.resolve({ data: [], error: null }),
    // Evolução do mês: só a quem mostra a melhor volta e as datas (a base de dados volta a ver).
    p.melhor_volta && p.datas ? supabase.rpc("evolucao_piloto", { p_nome: r.nome }) : Promise.resolve({ data: [], error: null }),
  ]);
  const ev = (evolucao.data ?? []) as Evolucao[];
  const vs = (voltas.data ?? []) as Volta[];
  const ss = (setups.data ?? []) as Setup[];
  const sep = SEP_DECIMAL[lang];
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const pais = p.pais ? new Intl.DisplayNames([HTML_LANG[lang]], { type: "region" }).of(p.pais) ?? p.pais : null;
  const data = (v: string | null) => (v ? new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeZone: "UTC" }).format(new Date(`${v}T00:00:00Z`)) : null);
  const pista = (v: string, jogo: string) => rotuloPista(v, d.conta.sessoes.pistaId, lang, jogo);
  const jogo = (v: string) => NOME_JOGO[v as Jogo] ?? v;
  const jogoCarro = (v: { jogo: string; carro?: string }) =>
    [jogo(v.jogo), v.carro ? nomeCarro(v.carro, lang, v.jogo) : null].filter(Boolean).join(" · ");
  const caixa = "flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-5 shadow-cartao";
  return (
    <main className="mx-auto flex w-full max-w-5xl flex-col gap-5 p-6">
      <header className="flex flex-col gap-1">
        <p className="text-sm tracking-wide text-texto-3 uppercase">{t.pagina}</p>
        <h1 className="font-titulo text-4xl font-bold">{p.nome_publico}</h1>
        {pais && <p className="text-texto-2">{t.pais}: {pais}</p>}
      </header>
      {p.licenca && (
        <p>
          <Link href={caminhoCartao(lang, p.nome_publico)} className="inline-flex min-h-11 items-center underline">{t.verLicenca}</Link>
        </p>
      )}
      {(p.melhor_volta || p.ultima_volta) && (
        <section aria-labelledby="voltas" className={caixa}>
          <h2 id="voltas" className="font-titulo text-2xl font-bold">{t.voltas}</h2>
          <p className="text-sm text-texto-3">{d.publico.verificacaoSimples}</p>
          {voltas.error ? (
            <p role="alert">{d.conta.indisponivel}</p>
          ) : vs.length === 0 ? (
            <p className="text-texto-2">{t.semVoltas}</p>
          ) : (
            <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="voltas">
              <table className="w-full text-left text-sm">
                <thead>
                  <tr className="border-b border-linha-forte">
                    <th scope="col" className="p-2">{t.pista}</th>
                    <th scope="col" className="p-2">{t.condicao}</th>
                    {p.melhor_volta && <th scope="col" className="p-2 text-right">{t.melhor}</th>}
                    {p.ultima_volta && <th scope="col" className="p-2 text-right">{t.ultima}</th>}
                  </tr>
                </thead>
                <tbody>
                  {vs.map((v) => (
                    <tr key={`${v.jogo}|${v.pista}|${v.carro}|${v.condicao}`} className="border-b border-linha">
                      <th scope="row" className="p-2 font-normal">{pista(v.pista, v.jogo)} <span className="text-texto-3">· {jogoCarro(v)}</span></th>
                      <td className="p-2">{v.condicao ? condicoes[v.condicao] ?? v.condicao : "—"}</td>
                      {p.melhor_volta && (
                        <td className="p-2 text-right tabular-nums">
                          {tempoVolta(v.melhor_ms, sep)}
                          {v.melhor_em && <span className="block text-xs text-texto-3">{data(v.melhor_em)}</span>}
                        </td>
                      )}
                      {p.ultima_volta && (
                        <td className="p-2 text-right tabular-nums">
                          {tempoVolta(v.ultima_ms, sep)}
                          {v.ultima_em && <span className="block text-xs text-texto-3">{data(v.ultima_em)}</span>}
                        </td>
                      )}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}
      {ev.length > 0 && (
        <section aria-labelledby="evolucao" className={caixa}>
          <h2 id="evolucao" className="font-titulo text-2xl font-bold">{t.evolucao}</h2>
          <p className="text-sm text-texto-3">{t.evolucaoTexto}</p>
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="evolucao">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">{t.pista}</th>
                  <th scope="col" className="p-2">{t.condicao}</th>
                  <th scope="col" className="p-2 text-right">{t.antes}</th>
                  <th scope="col" className="p-2 text-right">{t.noMes}</th>
                  <th scope="col" className="p-2 text-right">{t.diferenca}</th>
                </tr>
              </thead>
              <tbody>
                {ev.map((e) => (
                  <tr key={`${e.jogo}|${e.pista}|${e.carro}|${e.condicao}`} className="border-b border-linha">
                    <th scope="row" className="p-2 font-normal">{pista(e.pista, e.jogo)} <span className="text-texto-3">· {jogoCarro(e)}</span></th>
                    <td className="p-2">{e.condicao ? condicoes[e.condicao] ?? e.condicao : "—"}</td>
                    <td className="p-2 text-right tabular-nums">{tempoVolta(e.antes_ms, sep)}</td>
                    <td className="p-2 text-right tabular-nums">{tempoVolta(e.mes_ms, sep)}</td>
                    <td className={`p-2 text-right tabular-nums ${e.mes_ms < e.antes_ms ? "text-verde" : ""}`}>{deltaMs(e.mes_ms - e.antes_ms, sep)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
      {ss.length > 0 && (
        <section aria-labelledby="setups" className={caixa}>
          <h2 id="setups" className="font-titulo text-2xl font-bold">{t.setups}</h2>
          <ul className="flex flex-col gap-2">
            {ss.map((s) => (
              <li key={s.id}>
                <Link href={`/${lang}/biblioteca/${s.id}`} className="underline">
                  {[pista(s.pista, s.jogo), nomeCarro(s.carro, lang, s.jogo), condicoes[s.condicao] ?? s.condicao].filter(Boolean).join(" · ")}
                </Link>
                {s.tempo_ms ? <span className="tabular-nums text-texto-2"> · {tempoVolta(s.tempo_ms, sep)}</span> : null}
              </li>
            ))}
          </ul>
        </section>
      )}
      <p className="flex flex-wrap gap-4">
        <Link href={`/${lang}/classificacoes`} className="inline-flex min-h-11 items-center underline">{d.publico.classificacoes.titulo}</Link>
        <Link href={`/${lang}`} className="inline-flex min-h-11 items-center underline">{d.cartao.cta}</Link>
      </p>
    </main>
  );
}
