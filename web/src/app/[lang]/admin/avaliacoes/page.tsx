import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import type { Melhoria } from "@/lib/avaliacao";
import { rotuloCarro } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { tempoVolta } from "@/lib/tempos";
import { Cartao } from "../../_painel/blocos";
import { reverAvaliacao } from "./acoes";

// Super Admin → Avaliações (passo 4.10, PLANO §4.26): todas, as negativas também, e a média
// de todas. "Site" = o piloto aceitou que a avaliação apareça no site; em "Para o site" o
// Super Admin publica ou não a versão que leu (avaliacoes_site_admin / rever_avaliacao).
// Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Linha = { nome_publico: string; estrelas: number; frase: string | null; melhoria: Melhoria | null; mostrar_no_site: boolean; atualizado_em: string };
type Media = { total: number; media: number | null; por_estrelas: number[] };
type Site = { user_id: string; nome_publico: string; estrelas: number; frase: string | null; melhoria: Melhoria | null; consentimento_em: string; estado: "por_rever" | "publicada" | "recusada"; revista_em: string | null };
const ESTADO: Record<Site["estado"], string> = { por_rever: "Por rever", publicada: "Publicada", recusada: "Não publicada" };

function textoMelhoria(m: Melhoria | null) {
  return m ? `${m.jogo ?? "?"} · ${rotuloPista(m.pista, "Pista {id}", "pt")} · ${rotuloCarro(m.carro, "pt", m.jogo)} · ${m.condicao}: ${tempoVolta(m.antes_ms, ",")} → ${tempoVolta(m.agora_ms, ",")}` : "—";
}

export default async function AvaliacoesAdmin({ params, searchParams }: PageProps<"/[lang]/admin/avaliacoes">) {
  const { lang } = await params;
  const sp = await searchParams;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const [l, m, s] = await Promise.all([supabase.rpc("avaliacoes_admin"), supabase.rpc("avaliacoes_media"), supabase.rpc("avaliacoes_site_admin")]);
  const site = (s.data ?? []) as Site[];
  const linhas = (l.data ?? []) as Linha[];
  const media = ((m.data ?? []) as Media[])[0] ?? null;
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeZone: "Europe/Lisbon" });
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Avaliações</h1>
      <p className="text-texto-2">
        Pedidas a todos os pilotos 30 dias depois da primeira sessão. Todas contam para a média, as negativas também. Os
        números de melhoria são calculados a partir das voltas que a app enviou (com o token do piloto: não estão
        verificados, e apagar voltas antigas pode aumentar a melhoria até 10 %; rever antes de publicar).
      </p>
      {(l.error || m.error) && <p role="alert" className="text-vermelho-dado">Não foi possível ler as avaliações.</p>}
      {media && media.total > 0 && (
        <Cartao>
          <p className="text-lg">
            Média {String(media.media).replace(".", ",")} em {media.total} {media.total === 1 ? "avaliação" : "avaliações"} ·{" "}
            {media.por_estrelas.map((n, i) => `${i + 1}★ ${n}`).join(" · ")}
          </p>
        </Cartao>
      )}
      {linhas.length === 0 && !l.error ? (
        <p>Ainda não há avaliações.</p>
      ) : (
        <Cartao>
          <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-linha-forte">
                  <th scope="col" className="p-2">Piloto</th>
                  <th scope="col" className="p-2 text-right">Estrelas</th>
                  <th scope="col" className="p-2">Frase</th>
                  <th scope="col" className="p-2">Melhoria</th>
                  <th scope="col" className="p-2">Site</th>
                  <th scope="col" className="p-2">Data</th>
                </tr>
              </thead>
              <tbody>
                {linhas.map((x, i) => (
                  <tr key={i} className="border-b border-linha align-top">
                    <th scope="row" className="p-2 font-normal">{x.nome_publico}</th>
                    <td className="p-2 text-right tabular-nums">{x.estrelas}</td>
                    <td className="p-2 break-words">{x.frase ?? "—"}</td>
                    <td className="p-2">
                      {textoMelhoria(x.melhoria)}
                    </td>
                    <td className="p-2">{x.mostrar_no_site ? "Aceitou" : "Não"}</td>
                    <td className="p-2 whitespace-nowrap">{quando.format(new Date(x.atualizado_em))}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Cartao>
      )}
      <section aria-labelledby="site" className="flex flex-col gap-3">
        <h2 id="site" className="font-titulo text-2xl font-bold">Para o site</h2>
        <p className="text-texto-2">
          Só as que o piloto autorizou. Aparecem no site exatamente como estão aqui, com o nome público (os números só com a pista, a condição e os dois tempos; o site mostra as 60 mais recentes). Não publicar só por
          dados pessoais, conteúdo ilegal ou ofensivo, ou números pouco plausíveis; nunca por ter poucas estrelas (está
          escrito assim no site). Se o piloto mudar a avaliação ou o nome público, ou voltar a autorizar, volta a &quot;Por rever&quot; e sai do site
          até ser revista; se tirar a autorização, sai na hora.
        </p>
        <div aria-live="polite">
          {sp.ok === "1" && <p role="status" className="rounded-cartao border border-linha p-3">Guardado.</p>}
          {sp.erro === "mudou" && <p role="alert" className="rounded-cartao border border-vermelho-dado p-3">O piloto mudou a avaliação ou o nome, ou tirou a autorização entretanto. Lê a versão nova.</p>}
          {(sp.erro === "dados" || sp.erro === "geral") && <p role="alert" className="rounded-cartao border border-vermelho-dado p-3">Não foi possível guardar.</p>}
        </div>
        {s.error ? (
          <p role="alert" className="text-vermelho-dado">Não foi possível ler as avaliações para o site.</p>
        ) : site.length === 0 ? (
          <p>Nenhum piloto autorizou ainda.</p>
        ) : (
          <ul className="flex flex-col gap-3">
            {site.map((x) => (
              <li key={x.user_id}>
                <Cartao>
                  <p className="font-semibold">{x.nome_publico} · {x.estrelas} {x.estrelas === 1 ? "estrela" : "estrelas"} · {ESTADO[x.estado]}</p>
                  <p className="break-words whitespace-pre-line">{x.frase ?? "(sem frase)"}</p>
                  <p className="text-sm text-texto-2">{textoMelhoria(x.melhoria)}</p>
                  <p className="text-sm text-texto-3">
                    Autorizada em {quando.format(new Date(x.consentimento_em))}
                    {x.revista_em && x.estado !== "por_rever" ? ` · revista em ${quando.format(new Date(x.revista_em))}` : ""}
                  </p>
                  <div className="mt-2 flex flex-wrap gap-2">
                    {(["1", "0"] as const).map((v) => (
                      <form key={v} action={reverAvaliacao}>
                        <input type="hidden" name="lang" value={lang} />
                        <input type="hidden" name="user" value={x.user_id} />
                        <input type="hidden" name="versao" value={x.consentimento_em} />
                        <input type="hidden" name="nome" value={x.nome_publico} />
                        <input type="hidden" name="publicar" value={v} />
                        <button type="submit" disabled={x.estado === (v === "1" ? "publicada" : "recusada")}
                          className="min-h-11 border border-linha-forte px-4 font-semibold disabled:opacity-50">
                          {v === "1" ? "Publicar" : "Não publicar"}
                        </button>
                      </form>
                    ))}
                  </div>
                </Cartao>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
