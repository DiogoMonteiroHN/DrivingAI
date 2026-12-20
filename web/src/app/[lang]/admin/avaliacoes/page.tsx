import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { hasLocale } from "@/i18n/config";
import { exigirSuperAdmin } from "@/lib/admin";
import type { Melhoria } from "@/lib/avaliacao";
import { rotuloPista } from "@/lib/pistas";
import { tempoVolta } from "@/lib/tempos";
import { Cartao } from "../../_painel/blocos";

// Super Admin → Avaliações (passo 4.10, PLANO §4.26): todas, as negativas também, e a média
// de todas. "Site" = o piloto aceitou que a avaliação apareça no site (publicar ainda não
// está feito). Ferramenta interna: só em português.
export const metadata: Metadata = { robots: { index: false, follow: false } };

type Linha = { nome_publico: string; estrelas: number; frase: string | null; melhoria: Melhoria | null; mostrar_no_site: boolean; atualizado_em: string };
type Media = { total: number; media: number | null; por_estrelas: number[] };

export default async function AvaliacoesAdmin({ params }: PageProps<"/[lang]/admin/avaliacoes">) {
  const { lang } = await params;
  if (!hasLocale(lang)) notFound();
  const supabase = await exigirSuperAdmin();
  const [l, m] = await Promise.all([supabase.rpc("avaliacoes_admin"), supabase.rpc("avaliacoes_media")]);
  const linhas = (l.data ?? []) as Linha[];
  const media = ((m.data ?? []) as Media[])[0] ?? null;
  const quando = new Intl.DateTimeFormat("pt-PT", { dateStyle: "short", timeZone: "Europe/Lisbon" });
  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-5">
      <h1 id="titulo" className="font-titulo text-4xl font-bold">Avaliações</h1>
      <p className="text-texto-2">
        Pedidas a todos os pilotos 30 dias depois da primeira sessão. Todas contam para a média, as negativas também. Os
        números de melhoria são calculados a partir das voltas que a app enviou (com o token do piloto: não estão
        verificados, e apagar voltas antigas pode aumentar a melhoria até 10 %; rever antes de publicar). Publicar no site: em preparação (falta também a política de privacidade
        falar de avaliações).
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
                      {x.melhoria ? `${x.melhoria.jogo ?? "?"} · ${rotuloPista(x.melhoria.pista, "Pista {id}", "pt")} · ${x.melhoria.carro} · ${x.melhoria.condicao}: ${tempoVolta(x.melhoria.antes_ms, ",")} → ${tempoVolta(x.melhoria.agora_ms, ",")}` : "—"}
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
    </div>
  );
}
