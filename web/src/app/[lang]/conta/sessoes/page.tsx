import Link from "next/link";
import { CircleCheck, Flag, Timer } from "lucide-react";
import { notFound } from "next/navigation";
import { FUSO, hasLocale, HTML_LANG, SEP_DECIMAL } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import { exigirConta } from "@/lib/conta";
import { nomeCarroDaSessao } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { Cartao, CartaoResumo, Resumo, Separadores } from "../../_painel/blocos";
import { idPista, melhorVolta, tempoVolta } from "@/lib/tempos";

type Volta = { numero: number; tempo_ms: number | null; valida: boolean };
type Sessao = { id: string; created_at: string; jogo: string; pista: string; carro: string; tipo_sessao: string; condicoes: unknown; laps: Volta[] };

const JOGOS: Record<string, string> = { "f1-25": "F1 25", iracing: "iRacing", acc: "ACC", lmu: "Le Mans Ultimate" };

// As sessões do piloto que já chegaram à cloud (passo 2.3, parte 1), com as voltas.
export default async function Sessoes({ params, searchParams }: PageProps<"/[lang]/conta/sessoes">) {
  const { lang } = await params;
  const q = await searchParams;
  if (!hasLocale(lang)) notFound();
  const d = await getDictionary(lang);
  const sep = SEP_DECIMAL[lang];
  const t = d.conta.sessoes;
  // Sessão iniciada e 2FA (se o tiver); sem Supabase configurado: null.
  const conta = await exigirConta(lang, `/${lang}/conta/sessoes`);
  const supabase = conta?.supabase ?? null;
  let sessoes: Sessao[] = [];
  let falhou = false;
  if (conta) {
    // Só as do próprio (a RLS também deixa ver as dos colegas de equipa: essas vão noutra página).
    const { data, error } = await conta.supabase
      .from("sessions")
      .select("id, created_at, jogo, pista, carro, tipo_sessao, condicoes, laps(numero, tempo_ms, valida)")
      .eq("user_id", conta.user.id)
      .order("created_at", { ascending: false })
      .limit(50);
    falhou = !!error;
    sessoes = (data ?? []) as Sessao[];
  }
  const fmtData = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "medium", timeStyle: "short", timeZone: FUSO[lang] });
  const tipos = t.tipos as Record<string, string>;
  // Separadores por tipo de sessão (só os tipos que existem na lista); o escolhido vem do endereço.
  const presentes = Object.keys(tipos).filter((k) => sessoes.some((x) => x.tipo_sessao === k));
  const tipo = typeof q.tipo === "string" && presentes.includes(q.tipo) ? q.tipo : null;
  const lista = tipo ? sessoes.filter((x) => x.tipo_sessao === tipo) : sessoes;
  const voltas = lista.reduce((n, x) => n + x.laps.length, 0);
  const validas = lista.reduce((n, x) => n + x.laps.filter((v) => v.valida).length, 0);
  const num = new Intl.NumberFormat(HTML_LANG[lang]);
  return (
    <>
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
        <h1 id="titulo" className="font-titulo text-4xl font-bold">{t.titulo}</h1>
        {!supabase ? (
          <p className="text-lg text-texto-2">{d.conta.indisponivel}</p>
        ) : falhou ? (
          <p role="alert">{t.erro}</p>
        ) : sessoes.length === 0 ? (
          <p className="text-lg text-texto-2">{t.nenhuma}</p>
        ) : (
          <>
          <Resumo>
            <CartaoResumo icone={Timer} cor="cobre" rotulo={t.resumo.sessoes} valor={num.format(lista.length)} />
            <CartaoResumo icone={Flag} cor="texto-2" rotulo={t.resumo.voltas} valor={num.format(voltas)} />
            <CartaoResumo icone={CircleCheck} cor="verde" rotulo={t.resumo.validas} valor={num.format(validas)} />
          </Resumo>
          {sessoes.length >= 50 && <p className="text-sm text-texto-3">{t.resumo.limite}</p>}
          {presentes.length > 1 && (
            <Separadores rotulo={t.filtroTipo} itens={[
              { href: `/${lang}/conta/sessoes`, texto: t.todas, atual: tipo === null },
              ...presentes.map((k) => ({ href: `/${lang}/conta/sessoes?tipo=${k}`, texto: tipos[k], atual: tipo === k })),
            ]} />
          )}
          <Cartao>
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left">
              <thead>
                <tr className="border-b border-linha-forte text-sm text-texto-3">
                  <th scope="col" className="p-2">{t.quando}</th>
                  <th scope="col" className="p-2">{t.pista}</th>
                  <th scope="col" className="p-2">{t.tipo}</th>
                  <th scope="col" className="p-2 text-right">{t.voltas}</th>
                  <th scope="col" className="p-2 text-right">{t.melhor}</th>
                </tr>
              </thead>
              <tbody>
                {lista.map((s) => {
                  const id = idPista(s.pista);
                  // Só as categorias do F1 25, quando se sabem: nos outros jogos o carro é um código.
                  const carro = nomeCarroDaSessao(s, lang);
                  const validas = s.laps.filter((v) => v.valida).length;
                  return (
                    <tr key={s.id} className="border-b border-linha">
                      <td className="p-2 whitespace-nowrap">
                        <Link href={`/${lang}/conta/sessoes/${s.id}`} className="underline">{fmtData.format(new Date(s.created_at))}</Link>
                      </td>
                      <td className="p-2 whitespace-nowrap">
                        {JOGOS[s.jogo] ?? s.jogo} · {id === null ? t.pistaDesconhecida : rotuloPista(s.pista, t.pistaId, lang, s.jogo)}{carro && ` · ${carro}`}
                      </td>
                      <td className="p-2">{tipos[s.tipo_sessao] ?? s.tipo_sessao}</td>
                      <td className="p-2 text-right tabular-nums">
                        {t.voltasValidas.replace("{validas}", String(validas)).replace("{total}", String(s.laps.length))}
                      </td>
                      <td className="p-2 text-right font-titulo tabular-nums">{tempoVolta(melhorVolta(s.laps), sep)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          </Cartao>
          </>
        )}
        <p className="text-sm text-texto-3">{t.nota}</p>
      </div>
    </>
  );
}
