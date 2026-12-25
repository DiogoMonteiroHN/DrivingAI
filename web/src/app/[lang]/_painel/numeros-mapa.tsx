import { colocarNumeros, NUMEROS_LARGO, numerosEstreito, type desenho, type TamanhoNumeros } from "@/lib/mapa";

type Estilo = { titulo: string; /** Cor do dado (ex.: perde/ganha); sem cor é neutro. */ cor?: string | null };

/** Os números das curvas por cima do mapa da pista (sessão, Duelo e voltas abertas), dentro do
 *  `<svg>`. As em destaque numa caixa em cima da curva; as outras só um ponto e o número ao
 *  lado. Nunca uns por cima dos outros: quem não cabe vai para o lado, com um traço. No
 *  telemóvel desenham-se maiores (o mesmo mapa ocupa menos de metade). */
export function NumerosMapa({ d, destaque, estilo }: {
  d: ReturnType<typeof desenho>;
  destaque: (n: number) => boolean;
  estilo: (n: number) => Estilo;
}) {
  return (
    <>
      <g className="max-sm:hidden"><Numeros d={d} destaque={destaque} estilo={estilo} t={NUMEROS_LARGO} /></g>
      <g className="sm:hidden"><Numeros d={d} destaque={destaque} estilo={estilo} t={numerosEstreito(d)} /></g>
    </>
  );
}

function Numeros({ d, destaque, estilo, t }: Parameters<typeof NumerosMapa>[0] & { t: TamanhoNumeros }) {
  const numeros = colocarNumeros(d, destaque, t);
  const m = t.caixa / 2;
  return (
    <>
      {/* Os traços primeiro: um número nunca fica por baixo do traço de outro. */}
      {numeros.map((c) => (
        <g key={c.n}>
          {(c.em[0] !== c.xy[0] || c.em[1] !== c.xy[1]) && (
            <line x1={c.xy[0]} y1={c.xy[1]} x2={c.em[0]} y2={c.em[1]} stroke="var(--texto-3)" strokeWidth={2.5} />
          )}
          {!c.destaque && <circle cx={c.xy[0]} cy={c.xy[1]} r={t.outra / 6} fill="var(--texto-3)" stroke="var(--superficie)" strokeWidth={2} />}
        </g>
      ))}
      {numeros.map((c) => {
        const { titulo, cor } = estilo(c.n);
        const [x, y] = c.em;
        const caixa = { x: x - m, y: y - m, width: t.caixa, height: t.caixa, rx: 6 };
        return (
          <g key={c.n}>
            <title>{titulo}</title>
            {c.destaque ? (
              <>
                <rect {...caixa} fill="var(--superficie)" />
                {cor && <rect {...caixa} fill={cor} fillOpacity={0.2} />}
                <rect {...caixa} fill="none" stroke={cor ?? "var(--texto-3)"} strokeWidth={cor ? 5 : 2} />
              </>
            ) : (
              <circle cx={x} cy={y} r={t.outra / 2 - 2} fill="var(--superficie)" />
            )}
            <text x={x} y={y} textAnchor="middle" dominantBaseline="central" fontSize={c.destaque ? t.letra : t.letraOutra}
              fontWeight={c.destaque ? 600 : 400} fill={c.destaque ? "var(--texto)" : "var(--texto-3)"}>
              {c.n}
            </text>
          </g>
        );
      })}
    </>
  );
}
