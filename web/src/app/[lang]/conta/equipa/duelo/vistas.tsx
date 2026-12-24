import { caminho, IGUAL_MS, maisVelocidade, travaMaisTarde, type CurvaDuelo } from "@/lib/duelo";
import { desenho, type Mapa } from "@/lib/mapa";
import { alinhar, projetar, realNoJogo, type TracadoReal } from "@/lib/pista-real";
import { AtribuicaoOsm } from "../../../_painel/atribuicao-osm";
import { deltaMs, segundosSemSinal, type Sep } from "@/lib/tempos";

type T = Record<string, string>;
const troca = (s: string, v: Record<string, string | number>) =>
  Object.entries(v).reduce((a, [k, x]) => a.replaceAll(`{${k}}`, String(x)), s);

/** Estado de uma curva: perco, ganho ou igual (menos de 20 ms), ou sem medida. */
function estado(c: CurvaDuelo): "perco" | "ganho" | "igual" | null {
  if (c.perdaMs === null) return null;
  return c.perdaMs >= IGUAL_MS ? "perco" : c.perdaMs <= -IGUAL_MS ? "ganho" : "igual";
}

/** Os dois traços de velocidade: eu na cor do texto, o colega em cobre (skill design-web). */
export function GraficoTracos({ pontos, curvas, comprimentoM, colega, t, curvaCurta }: {
  pontos: { d: number; eu: number; colega: number }[]; curvas: CurvaDuelo[]; comprimentoM: number;
  colega: string; t: T; curvaCurta: string;
}) {
  if (pontos.length < 2) return <p className="text-texto-2">{t.tracosSemDados}</p>;
  const largura = 1000;
  const altura = 260;
  const maxV = Math.ceil(Math.max(...pontos.flatMap((p) => [p.eu, p.colega]), 1) / 50) * 50;
  const esc = { largura, altura, maxD: comprimentoM, maxV };
  const x = (d: number) => Math.round((d / comprimentoM) * largura);
  return (
    <figure className="flex flex-col gap-2">
      {/* No telemóvel o gráfico fica com largura mínima e desliza (as letras não encolhem). */}
      <div className="overflow-x-auto" tabIndex={0} role="region" aria-label={t.tracosTitulo}>
      <svg viewBox={`0 -24 ${largura} ${altura + 24}`} className="h-auto w-full min-w-[640px] rounded-lg border border-linha bg-superficie"
        role="img" aria-label={troca(t.tracosDescricao, { colega })}>
        {[0.25, 0.5, 0.75].map((k) => (
          <line key={k} x1={0} x2={largura} y1={altura * k} y2={altura * k} stroke="var(--linha)" strokeWidth={1} />
        ))}
        {curvas.map((c) => {
          const m = c.eu ?? c.colega;
          if (!m) return null;
          const cx = x((m.travagemM + m.aceleracaoM) / 2);
          return (
            <text key={c.curva} x={cx} y={-6} textAnchor="middle" fontSize={16} fill="var(--texto-3)">
              {troca(curvaCurta, { n: c.curva })}
            </text>
          );
        })}
        <path d={caminho(pontos.map((p) => ({ d: p.d, v: p.colega })), esc)} fill="none" stroke="var(--cobre)" strokeWidth={2.5} />
        <path d={caminho(pontos.map((p) => ({ d: p.d, v: p.eu })), esc)} fill="none" stroke="var(--texto)" strokeWidth={2} />
        <text x={largura - 6} y={altura - 8} textAnchor="end" fontSize={16} fill="var(--texto-3)">{troca(t.escala, { v: maxV })}</text>
      </svg>
      </div>
      <figcaption className="flex flex-wrap gap-x-6 gap-y-1 text-sm text-texto-2">
        <span><span aria-hidden className="mr-2 inline-block h-0.5 w-6 bg-texto align-middle" />{t.tu}</span>
        <span><span aria-hidden className="mr-2 inline-block h-0.5 w-6 bg-cobre align-middle" />{colega}</span>
        <span className="text-texto-3">{troca(t.eixo, { m: Math.round(comprimentoM) })}</span>
      </figcaption>
    </figure>
  );
}

/** Mapa com as curvas pintadas: verde onde sou mais rápido, vermelho onde perco. A cor vem
 *  sempre com o texto (sinal e rótulo no título de cada curva) para quem não a vê. */
export function MapaDuelo({ mapa, curvas, colega, sep, t, curvaLonga, real, osm }: {
  mapa: Mapa; curvas: CurvaDuelo[]; colega: string; sep: Sep; t: T; curvaLonga: string;
  /** Traçado real (OpenStreetMap), se houver para esta pista: alinhado com o contorno do
   *  jogo por mínimos quadrados (como no mapa da sessão); se não encaixar, não aparece. */
  real: TracadoReal | null;
  osm: { contribuidores: string; dados: string };
}) {
  const al = real ? alinhar(mapa.pts, projetar(real.lonlat)) : null;
  const ptsReal = real && al ? realNoJogo(real, al) : null;
  const d = desenho(mapa, 1000, 60, ptsReal ? [ptsReal] : []);
  const porCurva = new Map(curvas.map((c) => [c.curva, c]));
  return (
    <div className="flex flex-col gap-2">
      <svg viewBox={`0 0 ${d.largura} ${d.altura}`} className="h-auto w-full max-w-2xl rounded-lg border border-linha bg-superficie"
        role="img" aria-label={troca(t.mapaDescricao, { colega, n: d.curvas.length })}>
        {/* Sem o real, a faixa larga é o próprio traçado do jogo (como no mapa da sessão). */}
        <polygon points={ptsReal ? d.linha(ptsReal) : d.contorno} fill="none" stroke="var(--superficie-2)" strokeWidth={26} strokeLinejoin="round" />
        <polygon points={d.contorno} fill="none" stroke="var(--linha-forte)" strokeWidth={5} strokeLinejoin="round" />
        {d.curvas.map((c) => {
          const cd = porCurva.get(c.n);
          const e = cd ? estado(cd) : null;
          const cor = e === "perco" ? "var(--vermelho-dado)" : e === "ganho" ? "var(--verde)" : null;
          const rotulo = e === "perco" ? t.perdes : e === "ganho" ? t.ganhas : e === "igual" ? t.igual : t.semMedida;
          const valor = cd?.perdaMs != null ? ` (${deltaMs(cd.perdaMs, sep)} s)` : "";
          return (
            <g key={c.n}>
              <title>{`${troca(curvaLonga, { n: c.n })}: ${rotulo}${valor}`}</title>
              <rect x={c.xy[0] - 24} y={c.xy[1] - 24} width={48} height={48} rx={6} fill="var(--superficie)" />
              {cor && <rect x={c.xy[0] - 24} y={c.xy[1] - 24} width={48} height={48} rx={6} fill={cor} fillOpacity={0.2} />}
              <rect x={c.xy[0] - 24} y={c.xy[1] - 24} width={48} height={48} rx={6} fill="none"
                stroke={cor ?? "var(--texto-3)"} strokeWidth={cor ? 5 : 2} />
              <text x={c.xy[0]} y={c.xy[1]} textAnchor="middle" dominantBaseline="central" fontSize={26} fontWeight={600} fill="var(--texto)">
                {c.n}
              </text>
            </g>
          );
        })}
      </svg>
      <p className="text-sm text-texto-3">{t.mapaTexto}</p>
      {ptsReal && <AtribuicaoOsm t={osm} />}
    </div>
  );
}

/** Tabela curva a curva: eu e o colega lado a lado, e quanto ganho ou perco. */
export function TabelaDuelo({ curvas, colega, sep, t, curvaLonga }: {
  curvas: CurvaDuelo[]; colega: string; sep: Sep; t: T; curvaLonga: string;
}) {
  const m = (v: number | undefined) => (v === undefined ? "—" : troca(t.metros, { m: Math.round(v) }));
  const k = (v: number | undefined) => (v === undefined ? "—" : troca(t.kmh, { v: Math.round(v) }));
  return (
    <div className="relative overflow-x-auto" tabIndex={0} role="region" aria-labelledby="duelo-tabela">
      <table className="w-full text-sm tabular-nums">
        <caption className="sr-only">{t.tabelaTitulo}</caption>
        <thead>
          <tr className="border-b border-linha-forte text-texto-3">
            <th scope="col" className="p-2 text-left">{t.curva}</th>
            <th scope="col" className="p-2 text-right">{t.travagem}</th>
            <th scope="col" className="p-2 text-right">{t.vmin}</th>
            <th scope="col" className="p-2 text-right">{t.aceleracao}</th>
            <th scope="col" className="p-2 text-right">{troca(t.diferenca, { colega })}</th>
          </tr>
        </thead>
        <tbody>
          {curvas.map((c) => {
            const e = estado(c);
            const cor = e === "perco" ? "text-vermelho-dado" : e === "ganho" ? "text-verde" : "";
            const rotulo = e === "perco" ? t.perdes : e === "ganho" ? t.ganhas : e === "igual" ? t.igual : t.semMedida;
            return (
              <tr key={c.curva} className="border-b border-linha align-top">
                <th scope="row" className="p-2 text-left font-normal">{troca(curvaLonga, { n: c.curva })}</th>
                {([
                  [m(c.eu?.travagemM), m(c.colega?.travagemM)],
                  [k(c.eu?.vminKmh), k(c.colega?.vminKmh)],
                  [m(c.eu?.aceleracaoM), m(c.colega?.aceleracaoM)],
                ] as const).map(([a, b], i) => (
                  <td key={i} className="p-2 text-right">
                    <span className="block">{a}<span className="sr-only"> ({t.tu})</span></span>
                    <span className="block text-cobre">{b}<span className="sr-only"> ({colega})</span></span>
                  </td>
                ))}
                <td className={`p-2 text-right ${cor}`}>
                  {c.perdaMs === null ? "—" : e === "igual" ? `±${segundosSemSinal(c.perdaMs, sep)}` : deltaMs(c.perdaMs, sep)}
                  <span className="sr-only"> ({rotulo})</span>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

/** A frase de cima: onde perco mais e porquê (travagem e velocidade no meio da curva). */
export function fraseResumo(pior: CurvaDuelo | null, curvasMedidas: number, colega: string, sep: Sep, t: T): string {
  if (!pior || pior.perdaMs === null) {
    // Só se diz "não perdes" quando há curvas medidas: sem medidas, não se afirma nada.
    return curvasMedidas > 0 ? troca(t.resumoNada, { colega }) : t.resumoSemMedidas;
  }
  const partes: string[] = [];
  const tarde = travaMaisTarde(pior);
  if (tarde !== null && Math.abs(tarde) >= 5) partes.push(troca(tarde > 0 ? t.travaMaisTarde : t.travaMaisCedo, { m: Math.abs(tarde) }));
  const vel = maisVelocidade(pior);
  if (vel !== null && Math.abs(vel) >= 2) partes.push(troca(vel > 0 ? t.maisVel : t.menosVel, { v: Math.abs(vel) }));
  const base = troca(t.resumoPerdes, { n: pior.curva, s: segundosSemSinal(pior.perdaMs, sep), colega });
  return partes.length ? `${base} ${troca(t.resumoPorque, { colega, coisas: partes.join(t.e) })}` : base;
}

