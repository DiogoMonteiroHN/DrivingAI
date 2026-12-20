import { type Grelha, segundos } from "@/lib/microsetores";
import { deltaMs, type Sep, tempoVolta } from "@/lib/tempos";

type Textos = {
  titulo: string; texto: string; ideal: string; idealTexto: string; melhor: string;
  volta: string; micro: string; microLongo: string; eMelhor: string; atras: string;
};

/** Grelha de microsetores: a linha "Melhor" com o melhor tempo de cada pedaço (roxo) e,
 *  em cada volta, quanto ficou atrás dele. Por cima, a volta ideal (soma dos melhores). */
export function GrelhaMicrosetores({ g, t, sep }: { g: Grelha | null; t: Textos; sep: Sep }) {
  if (!g) return null;
  const idx = Array.from({ length: g.n }, (_, i) => i);
  return (
    <section className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5" aria-labelledby="micro-titulo">
      <h2 id="micro-titulo" className="font-titulo text-2xl font-bold">{t.titulo}</h2>
      <p className="text-texto-2">{t.texto.replace("{n}", String(g.n))}</p>
      <p className="text-lg">
        {t.ideal}: <span className="font-titulo text-2xl tabular-nums text-roxo">{tempoVolta(g.ideal, sep)}</span>
        <span className="block text-base text-texto-2">{t.idealTexto.replace("{d}", deltaMs(g.ideal - g.melhorVolta, sep))}</span>
      </p>
      <div className="overflow-x-auto" tabIndex={0} role="region" aria-labelledby="micro-titulo">
        <table className="text-sm tabular-nums">
          <caption className="sr-only">{t.titulo}</caption>
          <thead>
            <tr className="border-b border-linha-forte text-texto-3">
              <th scope="col" className="p-2 text-left">{t.volta}</th>
              {idx.map((i) => (
                <th key={i} scope="col" className="p-2 text-right">
                  <abbr title={t.microLongo.replace("{n}", String(i + 1))} className="no-underline">
                    {t.micro.replace("{n}", String(i + 1))}
                  </abbr>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            <tr className="border-b border-linha-forte">
              <th scope="row" className="p-2 text-left font-normal">{t.melhor}</th>
              {g.melhores.map((m, i) => (
                <td key={i} className="p-2 text-right text-roxo">{segundos(m, sep)}</td>
              ))}
            </tr>
            {g.voltas.map((v) => (
              <tr key={v.numero} className="border-b border-linha">
                <th scope="row" className="p-2 text-left font-normal">{v.numero}</th>
                {v.ms.map((m, i) => {
                  // Cor e texto: quem não vê a cor lê o número e o rótulo.
                  const d = m - g.melhores[i];
                  const rotulo = d === 0 ? t.eMelhor : t.atras;
                  return (
                    <td key={i} className={`p-2 text-right ${d === 0 ? "text-roxo" : "text-amarelo"}`} title={rotulo}>
                      {d === 0 ? `0${sep}000` : deltaMs(d, sep)}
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
