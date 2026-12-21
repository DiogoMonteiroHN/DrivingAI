import Link from "next/link";
import { Cartao } from "../../../_painel/blocos";
import { condicaoDaSessao } from "@/lib/biblioteca";
import { exigirConta } from "@/lib/conta";
import { idPista, type Sep, tempoVolta } from "@/lib/tempos";

type Supabase = NonNullable<Awaited<ReturnType<typeof exigirConta>>>["supabase"];

/** Uma linha de `setup_recomendado` (migração 20261220034000). Sem ids de contas nem de voltas. */
type Recomendado = {
  id: string; autor: string; temperatura_pista: number | null; temperatura_origem: string | null;
  tempo_ms: number | null; avaliacao_media: number | string; avaliacoes: number;
  autor_licenca: string | null; mesmo_nivel: boolean; temperatura_perto: boolean; estado_regras: string | null;
};

export type TextosRecomendado = {
  titulo: string; texto: string; recomendado: string; alternativa: string; porque: string;
  motivoBase: string; motivoNivel: string; motivoTemperatura: string; motivoTemperaturaPiloto: string; porVerificar: string; motivoAvaliacao: string; motivoAvaliacao1: string;
  vazio: string; semCondicao: string; verBiblioteca: string; nota: string;
};

/** O engenheiro recomenda um setup da biblioteca para a pista, o carro e a condição desta
 *  sessão (2.8). Só no site, sem IA: a ordem vem da base de dados. Se a leitura falhar (por
 *  exemplo, a migração ainda não está aplicada), o cartão não aparece. */
export async function SetupRecomendado({ supabase, sessao, jogo, pista, condicoes, lang, sep, t, ver, semTempo, niveis }: {
  supabase: Supabase; sessao: string; jogo: string; pista: string; condicoes: unknown; lang: string; sep: Sep;
  t: TextosRecomendado; ver: string; semTempo: string; niveis: Record<string, string>;
}) {
  const condicao = condicaoDaSessao(condicoes);
  const { data, error } = await supabase.rpc("setup_recomendado", { p_sessao: sessao });
  if (error) return null;
  const linhas = (data ?? []) as Recomendado[];
  // A biblioteca no site só mostra o F1 25 (pistas "pista:N").
  const pid = jogo === "f1-25" ? idPista(pista) : null;
  const biblioteca = `/${lang}/biblioteca${pid !== null ? `?pista=${pid}${condicao ? `&condicao=${condicao}` : ""}` : ""}`;
  const nivel = (n: string | null) => (n && Object.hasOwn(niveis, n) ? niveis[n] : null);
  return (
    <Cartao titulo={t.titulo} idTitulo="recomendado-titulo">
      <p className="text-texto-2">{t.texto}</p>
      {linhas.length === 0 ? (
        <p>{condicao ? t.vazio : t.semCondicao}</p>
      ) : (
        <ol className="flex flex-col gap-2">
          {linhas.map((r, i) => {
            const motivos = [t.motivoBase];
            const n = nivel(r.autor_licenca);
            if (r.mesmo_nivel && n) motivos.push(t.motivoNivel.replace("{nivel}", n));
            if (r.temperatura_perto && r.temperatura_pista !== null) {
              const txt = r.temperatura_origem === "piloto" ? t.motivoTemperaturaPiloto : t.motivoTemperatura;
              motivos.push(txt.replace("{t}", String(r.temperatura_pista)));
            }
            if (r.avaliacoes > 0) {
              const media = Number(r.avaliacao_media).toFixed(1).replace(".", sep);
              motivos.push((r.avaliacoes === 1 ? t.motivoAvaliacao1 : t.motivoAvaliacao)
                .replace("{media}", media).replace("{n}", String(r.avaliacoes)));
            }
            return (
              <li key={r.id} className="rounded-lg border border-linha p-3">
                <p className="text-sm text-texto-3">{i === 0 ? t.recomendado : t.alternativa}</p>
                <p className="font-semibold">
                  {r.autor}
                  {" · "}
                  <span className="font-titulo tabular-nums">{r.tempo_ms ? tempoVolta(r.tempo_ms, sep) : semTempo}</span>
                </p>
                <p className="text-texto-2">{t.porque} {motivos.join(" · ")}</p>
                {r.estado_regras === "por_verificar" && <p className="text-sm text-texto-3">{t.porVerificar}</p>}
                <Link href={`/${lang}/biblioteca/${r.id}`} className="inline-flex min-h-11 items-center underline">{ver}</Link>
              </li>
            );
          })}
        </ol>
      )}
      <Link href={biblioteca} className="inline-flex min-h-11 w-fit items-center underline">{t.verBiblioteca}</Link>
      <p className="text-sm text-texto-3">{t.nota}</p>
    </Cartao>
  );
}
