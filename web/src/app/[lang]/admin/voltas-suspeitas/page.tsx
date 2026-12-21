import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import { rotuloPista } from "@/lib/pistas";
import { tempoVolta } from "@/lib/tempos";
import { rotuloMotivos } from "@/lib/voltas-suspeitas";
import { Cartao } from "../../_painel/blocos";

// Super Admin → Voltas suspeitas (passo 4.5): voltas que ficaram de fora das classificações
// públicas por falharem a verificação de plausibilidade (setores, velocidade média, ficheiro
// da telemetria). As do desafio semanal e dos campeonatos estão nas páginas de cada um.
// Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Suspeita = {
  nome_publico: string; jogo: string; pista: string; condicao: string | null;
  tempo_ms: number; quando: string; motivos: unknown;
};

const DIAS = [7, 30, 90, 365] as const;

export default async function VoltasSuspeitasAdmin({ params, searchParams }: PageProps<"/[lang]/admin/voltas-suspeitas">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const sp = await searchParams;
  const pedido = Number(sp.dias);
  const dias = DIAS.find((d) => d === pedido) ?? 30;
  const supabase = await exigirSuperAdmin();
  const { data, error } = await supabase.rpc("voltas_suspeitas_publicas", { p_dias: dias });
  const lista = (data ?? []) as Suspeita[];
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeStyle: "short", timeZone: "UTC" });
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Voltas suspeitas</h1>
      <p className="text-texto-2">
        As voltas são escritas pela app com a conta do piloto. O servidor faz uma verificação simples de plausibilidade:
        os setores têm de somar o tempo, a velocidade média não pode passar de 300 km/h no comprimento oficial da pista,
        e o ficheiro da telemetria tem de estar no Storage com um tamanho possível. As que falham não entram nas
        classificações públicas, na página pública do piloto, na comparação anónima, no desafio semanal nem nos
        campeonatos (aqui, o ficheiro tem também de chegar antes do fim). Não mexem na licença do piloto. Um tempo falso
        plausível ainda passa: isto não é uma verificação completa.
      </p>
      <p className="text-sm text-texto-3">Os limites são uma proposta, a afinar com voltas reais (explicados na migração 20261220040000).</p>

      <Cartao titulo="Classificações públicas" idTitulo="lista">
        <nav aria-label="Período" className="flex flex-wrap gap-3">
          {DIAS.map((d) => (
            <a key={d} href={`/${lang}/admin/voltas-suspeitas?dias=${d}`} aria-current={d === dias ? "page" : undefined}
              className={`inline-flex min-h-11 items-center underline ${d === dias ? "font-bold" : ""}`}>
              Últimos {d} dias
            </a>
          ))}
        </nav>
        {error ? (
          <p role="alert" className="text-vermelho-dado">Não foi possível ler as voltas suspeitas.</p>
        ) : lista.length === 0 ? (
          <p>Nenhuma nos últimos {dias} dias.</p>
        ) : (
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="lista">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">Chegou (UTC)</th>
                  <th scope="col" className="p-2">Piloto</th>
                  <th scope="col" className="p-2">Pista</th>
                  <th scope="col" className="p-2">Condição</th>
                  <th scope="col" className="p-2 text-right">Tempo</th>
                  <th scope="col" className="p-2">Motivos</th>
                </tr>
              </thead>
              <tbody>
                {lista.map((s, i) => (
                  <tr key={i} className="border-b border-linha align-top">
                    <td className="p-2 whitespace-nowrap">{quando.format(new Date(s.quando))}</td>
                    <th scope="row" className="p-2 font-normal">{s.nome_publico}</th>
                    <td className="p-2">{rotuloPista(s.pista, "Pista {id}", "pt", s.jogo)}</td>
                    <td className="p-2">{s.condicao ?? "—"}</td>
                    <td className="p-2 text-right tabular-nums">{tempoVolta(s.tempo_ms, ",")}</td>
                    <td className="p-2">{rotuloMotivos(s.motivos)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <p className="text-sm text-texto-3">
          Só voltas de pilotos que mostram a melhor volta, em pistas públicas e visíveis, válidas para o jogo. As 200 mais
          recentes. Por agora não há forma de as aprovar à mão.
        </p>
      </Cartao>
    </div>
  );
}
