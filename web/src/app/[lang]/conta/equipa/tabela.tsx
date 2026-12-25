import { HTML_LANG, type Locale, SEP_DECIMAL } from "@/i18n/config";
import type { getDictionary } from "@/i18n/dictionaries";
import { gruposEquipa, type LinhaEquipa } from "@/lib/equipa";
import { nomePeriodo, type Periodo } from "@/lib/progresso";
import { type CategoriaCerta, dizerCarro, nomeCarroCerto } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { deltaMs, tempoVolta } from "@/lib/tempos";

type Dic = Awaited<ReturnType<typeof getDictionary>>;

/** Uma tabela por pista, carro e condição: os colegas pela melhor volta do período. */
export function TabelaEquipa({ linhas, certa, periodo, inicio, lang, d }: {
  linhas: LinhaEquipa[]; certa: CategoriaCerta; periodo: Periodo; inicio: string; lang: Locale; d: Dic;
}) {
  const sep = SEP_DECIMAL[lang];
  const t = d.conta.equipa;
  const grupos = gruposEquipa(linhas);
  const condicoes = d.conta.progresso.condicoes as Record<string, string>;
  const quando = nomePeriodo(periodo, inicio, HTML_LANG[lang], d.conta.progresso.semanaDe);
  if (grupos.length === 0) return <p className="text-lg text-texto-2">{t.nenhum.replace("{periodo}", quando)}</p>;
  const comCarro = dizerCarro(grupos.map((g) => g.carro));
  return (
    <div className="flex flex-col gap-6">
      <p className="text-texto-3">{quando}</p>
      {grupos.map((g, i) => {
        const titulo = [
          rotuloPista(g.pista, d.conta.sessoes.pistaId, lang),
          comCarro ? nomeCarroCerto(g.carro, certa(g), lang) ?? g.carro : null,
          condicoes[g.condicao] ?? g.condicao,
        ].filter(Boolean).join(" · ");
        return (
          <section key={`${g.pista}|${g.carro}|${g.condicao}`} aria-labelledby={`eq-${i}`} className="flex flex-col gap-2">
            <h3 id={`eq-${i}`} className="font-titulo text-xl font-bold">{titulo}</h3>
            <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby={`eq-${i}`}>
              <table className="w-full text-left">
                <thead>
                  <tr className="border-b border-linha-forte text-sm text-texto-3">
                    <th scope="col" className="p-2 text-right">{t.posicao}</th>
                    <th scope="col" className="p-2">{t.piloto}</th>
                    <th scope="col" className="p-2 text-right">{t.melhor}</th>
                    <th scope="col" className="p-2 text-right">{t.atras}</th>
                    <th scope="col" className="p-2 text-right">{t.media}</th>
                    <th scope="col" className="p-2 text-right">{t.voltas}</th>
                  </tr>
                </thead>
                <tbody>
                  {g.pilotos.map((p) => (
                    <tr key={p.piloto} className={`border-b border-linha ${p.sou_eu ? "bg-superficie-2" : ""}`}>
                      <td className="p-2 text-right tabular-nums">{p.posicao}</td>
                      <th scope="row" className="p-2 font-normal">
                        {p.piloto}
                        {p.sou_eu && <span className="ml-2 text-sm text-texto-3">({t.tu})</span>}
                      </th>
                      <td className={`p-2 text-right font-titulo tabular-nums ${p.posicao === 1 ? "text-roxo" : ""}`}>{tempoVolta(p.melhor_ms, sep)}</td>
                      <td className="p-2 text-right tabular-nums">{p.atras_ms === 0 ? "—" : deltaMs(p.atras_ms, sep)}</td>
                      <td className="p-2 text-right font-titulo tabular-nums">{tempoVolta(p.media_ms, sep)}</td>
                      <td className="p-2 text-right tabular-nums">{p.voltas}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>
        );
      })}
    </div>
  );
}
