import { HTML_LANG, type Locale, SEP_DECIMAL } from "@/i18n/config";
import type { getDictionary } from "@/i18n/dictionaries";
import { type Linha, nomePeriodo, type Periodo } from "@/lib/progresso";
import { type CategoriaCerta, dizerCarro, nomeCarroCerto } from "@/lib/carros";
import { rotuloPista } from "@/lib/pistas";
import { diferenca, tempoVolta } from "@/lib/tempos";

type Dic = Awaited<ReturnType<typeof getDictionary>>;

/** Tabela do progresso: uma linha por pista, carro e condição. `certa`: sabe-se a categoria do carro. */
export function TabelaProgresso({ linhas, certa, periodo, lang, d }: { linhas: Linha[]; certa: CategoriaCerta; periodo: Periodo; lang: Locale; d: Dic }) {
  const t = d.conta.progresso;
  const sep = SEP_DECIMAL[lang];
  const condicoes = t.condicoes as Record<string, string>;
  const pista = (p: string) => rotuloPista(p, d.conta.sessoes.pistaId, lang);
  // Com mais de um carro, ou só com uma categoria do F1 25 que não é o F1 (ex.: só F2).
  const comCarro = dizerCarro(linhas.map((l) => l.carro));
  const quando = (inicio: string) => nomePeriodo(periodo, inicio, HTML_LANG[lang], t.semanaDe);
  return (
    <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="titulo">
      <table className="w-full text-left">
        <caption className="sr-only">{t.periodos[periodo]}</caption>
        <thead>
          <tr className="border-b border-linha-forte text-sm text-texto-3">
            <th scope="col" className="p-2">{t.pista}</th>
            {comCarro && <th scope="col" className="p-2">{t.carro}</th>}
            <th scope="col" className="p-2">{t.condicao}</th>
            <th scope="col" className="p-2">{t.periodo}</th>
            <th scope="col" className="p-2 text-right">{t.melhor}</th>
            <th scope="col" className="p-2 text-right">{t.face}</th>
            <th scope="col" className="p-2 text-right">{t.voltas}</th>
            <th scope="col" className="p-2 text-right">{t.consistencia}</th>
          </tr>
        </thead>
        <tbody>
          {linhas.map((l) => {
            const melhorou = l.diferenca !== null && l.diferenca < 0;
            const piorou = l.diferenca !== null && l.diferenca > 0;
            return (
              <tr key={`${l.pista}|${l.carro}|${l.condicao}`} className="border-b border-linha">
                <th scope="row" className="p-2 font-normal">{pista(l.pista)}</th>
                {comCarro && <td className="p-2 whitespace-nowrap">{nomeCarroCerto(l.carro, certa({ ...l, desde: (l.anterior ?? l.atual).inicio }), lang) ?? l.carro}</td>}
                <td className="p-2">{condicoes[l.condicao] ?? l.condicao}</td>
                <td className="p-2 whitespace-nowrap">{quando(l.atual.inicio)}</td>
                <td className="p-2 text-right font-titulo tabular-nums">{tempoVolta(l.atual.melhor_ms, sep)}</td>
                <td className={`p-2 text-right tabular-nums ${melhorou ? "text-verde" : piorou ? "text-vermelho-dado" : ""}`}>
                  {l.anterior ? (
                    <>
                      {diferenca(l.atual.melhor_ms, l.anterior.melhor_ms, sep)}
                      <span className="block text-xs text-texto-3">{t.vs.replace("{periodo}", quando(l.anterior.inicio))}</span>
                      <span className="sr-only"> ({melhorou ? t.maisRapido : piorou ? t.maisLento : t.igual})</span>
                    </>
                  ) : (
                    <span className="text-texto-3">{t.primeiro}</span>
                  )}
                </td>
                <td className="p-2 text-right tabular-nums">{l.atual.voltas}</td>
                <td className="p-2 text-right tabular-nums">{l.atual.consistencia ?? "—"}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
