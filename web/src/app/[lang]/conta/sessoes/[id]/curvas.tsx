import { deltaMs } from "@/lib/tempos";

export type Medida = { curva: number; delta_ms: number | null; vmin_kmh: number | null; travagem_m: number | null };
export type VoltaCurvas = { numero: number; valida: boolean; corner_metrics: Medida[] };

type Textos = { titulo: string; texto: string; volta: string; curva: string; ganhou: string; perdeu: string; igual: string };

/** Tabela curva a curva: cada volta (linha) e cada curva (coluna), com o tempo ganho ou
 *  perdido face à volta de referência. Só voltas válidas com medidas; nada estimado. */
export function TabelaCurvas({ voltas, t }: { voltas: VoltaCurvas[]; t: Textos }) {
  const comMedidas = voltas.filter((v) => v.valida && v.corner_metrics.length > 0);
  if (comMedidas.length === 0) return null;
  const curvas = [...new Set(comMedidas.flatMap((v) => v.corner_metrics.map((m) => m.curva)))].sort((a, b) => a - b);
  return (
    <section className="flex flex-col gap-3" aria-labelledby="curvas-titulo">
      <h2 id="curvas-titulo" className="font-titulo text-2xl font-bold">{t.titulo}</h2>
      <p className="text-texto-2">{t.texto}</p>
      <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="curvas-titulo">
        <table className="text-sm tabular-nums">
          <caption className="sr-only">{t.titulo}</caption>
          <thead>
            <tr className="border-b border-linha-forte text-texto-3">
              <th scope="col" className="p-2 text-left">{t.volta}</th>
              {curvas.map((c) => (
                <th key={c} scope="col" className="p-2 text-right">{t.curva.replace("{n}", String(c))}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {comMedidas.sort((a, b) => a.numero - b.numero).map((v) => (
              <tr key={v.numero} className="border-b border-linha">
                <th scope="row" className="p-2 text-left font-normal">{v.numero}</th>
                {curvas.map((c) => {
                  const m = v.corner_metrics.find((x) => x.curva === c);
                  const d = m?.delta_ms ?? null;
                  // Cor e texto: quem não vê a cor lê o sinal e o rótulo.
                  const cor = d === null ? "" : d > 20 ? "text-vermelho-dado" : d < -20 ? "text-verde" : "";
                  const rotulo = d === null ? "—" : d > 20 ? t.perdeu : d < -20 ? t.ganhou : t.igual;
                  return (
                    <td key={c} className={`p-2 text-right ${cor}`} title={rotulo}>
                      {deltaMs(d)}
                      <span className="sr-only"> ({rotulo})</span>
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
