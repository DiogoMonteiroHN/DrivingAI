import { deltaMs, segundosSemSinal, type Sep } from "@/lib/tempos";

export type Medida = { curva: number; delta_ms: number | null };
export type VoltaCurvas = { numero: number; valida: boolean; corner_metrics: Medida[] };

type Textos = {
  titulo: string; texto: string; volta: string; curva: string; curvaLonga: string;
  ganhou: string; perdeu: string; igual: string;
};

/** Tabela curva a curva: cada volta (linha) e cada curva (coluna), com o tempo ganho ou
 *  perdido face à volta de referência. Só voltas válidas com medidas; nada estimado. */
export function TabelaCurvas({ voltas, t, sep }: { voltas: VoltaCurvas[]; t: Textos; sep: Sep }) {
  const comMedidas = voltas.filter((v) => v.valida && v.corner_metrics.length > 0);
  if (comMedidas.length === 0) return null;
  const curvas = [...new Set(comMedidas.flatMap((v) => v.corner_metrics.map((m) => m.curva)))].sort((a, b) => a - b);
  return (
    <section className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5" aria-labelledby="curvas-titulo">
      <h2 id="curvas-titulo" className="font-titulo text-2xl font-bold">{t.titulo}</h2>
      <p className="text-texto-2">{t.texto}</p>
      <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="curvas-titulo">
        <table className="text-sm tabular-nums">
          <caption className="sr-only">{t.titulo}</caption>
          <thead>
            <tr className="border-b border-linha-forte text-texto-3">
              <th scope="col" className="p-2 text-left">{t.volta}</th>
              {curvas.map((c) => (
                <th key={c} scope="col" className="p-2 text-right">
                  <abbr title={t.curvaLonga.replace("{n}", String(c))} className="no-underline">{t.curva.replace("{n}", String(c))}</abbr>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {comMedidas.sort((a, b) => a.numero - b.numero).map((v) => {
              const porCurva = new Map(v.corner_metrics.map((m) => [m.curva, m.delta_ms]));
              return (
                <tr key={v.numero} className="border-b border-linha">
                  <th scope="row" className="p-2 text-left font-normal">{v.numero}</th>
                  {curvas.map((c) => {
                    const d = porCurva.get(c) ?? null;
                    // Menos de 20 ms para um lado ou outro conta como igual (e mostra-se ±).
                    // Cor e texto: quem não vê a cor lê o sinal e o rótulo.
                    const perdeu = d !== null && d >= 20;
                    const ganhou = d !== null && d <= -20;
                    const cor = perdeu ? "text-vermelho-dado" : ganhou ? "text-verde" : "";
                    const rotulo = perdeu ? t.perdeu : ganhou ? t.ganhou : t.igual;
                    return (
                      <td key={c} className={`p-2 text-right ${cor}`} title={d === null ? undefined : rotulo}>
                        {d === null ? "—" : perdeu || ganhou ? deltaMs(d, sep) : `±${segundosSemSinal(d, sep)}`}
                        {d !== null && <span className="sr-only"> ({rotulo})</span>}
                      </td>
                    );
                  })}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
}
