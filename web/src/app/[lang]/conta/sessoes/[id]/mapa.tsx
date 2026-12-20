import { desenho, type Mapa } from "@/lib/mapa";

type Textos = { titulo: string; texto: string; partida: string; curvaLonga: string; descricao: string };

/** Mapa da pista com as curvas numeradas (a mesma numeração da tabela curva a curva). */
export function MapaPista({ escolhido, t }: { escolhido: { mapa: Mapa; volta: number } | null; t: Textos }) {
  if (!escolhido) return null;
  const d = desenho(escolhido.mapa);
  const descricao = t.descricao
    .replace("{volta}", String(escolhido.volta))
    .replace("{n}", String(d.curvas.length));
  return (
    <section className="flex flex-col gap-3 rounded-cartao border border-linha bg-superficie p-4 shadow-cartao sm:p-5" aria-labelledby="mapa-titulo">
      <h2 id="mapa-titulo" className="font-titulo text-2xl font-bold">{t.titulo}</h2>
      <p className="text-texto-2">{t.texto.replace("{volta}", String(escolhido.volta))}</p>
      <svg
        viewBox={`0 0 ${d.largura} ${d.altura}`}
        className="h-auto w-full max-w-2xl rounded-lg border border-linha bg-superficie"
        role="img"
        aria-label={descricao}
      >
        <polygon points={d.contorno} fill="none" stroke="var(--superficie-2)" strokeWidth={26} strokeLinejoin="round" />
        <polygon points={d.contorno} fill="none" stroke="var(--linha-forte)" strokeWidth={5} strokeLinejoin="round" />
        <g>
          <title>{t.partida}</title>
          <circle cx={d.partida[0]} cy={d.partida[1]} r={13} fill="var(--texto)" stroke="var(--superficie)" strokeWidth={5} />
        </g>
        {d.curvas.map((c) => (
          <g key={c.n}>
            <title>{t.curvaLonga.replace("{n}", String(c.n))}</title>
            <rect x={c.xy[0] - 22} y={c.xy[1] - 22} width={44} height={44} rx={6} fill="var(--superficie)" stroke="var(--texto-3)" strokeWidth={2} />
            <text x={c.xy[0]} y={c.xy[1]} textAnchor="middle" dominantBaseline="central" fontSize={26} fontWeight={600} fill="var(--texto)">
              {c.n}
            </text>
          </g>
        ))}
      </svg>
      <p className="text-sm text-texto-3"><span aria-hidden="true">● </span>{t.partida}</p>
    </section>
  );
}
