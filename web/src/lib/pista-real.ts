/** Traçado real das pistas (OpenStreetMap, ODbL) e o que se desenha por cima dele.
 *
 *  Os traçados são preparados uma vez por `scripts/pistas_osm.py` e guardados em
 *  `web/public/dados/pistas-osm.json` (público, por causa da ODbL: ver docs/legal/marcas-e-licencas.md). O site nunca pede
 *  nada ao OpenStreetMap em direto. Funções puras: os testes correm no Node sem o Next. */

import type { Mapa } from "./mapa";

type P = [number, number];

/** Uma pista no ficheiro: contorno em [longitude, latitude] (graus, WGS84), fechado
 *  implicitamente (o último ponto liga ao primeiro). `curvas`: só as que o OpenStreetMap
 *  numera (nós com "Turn 3", "Curva 3"…); muitas pistas não têm nenhuma. */
export type TracadoReal = {
  jogo: string;
  pista: number;
  nome: string;
  osm: { tipo: "relation" | "way"; ids: number[] };
  extraido_em: string;
  lonlat: P[];
  curvas: [number, number, number][];
};

export type FicheiroPistas = {
  licenca: string;
  atribuicao: string;
  fonte: string;
  /** Pistas que o script vai preparar (`PISTAS` em scripts/pistas_osm.py). */
  em_preparacao?: { jogo: string; pista: number }[];
  pistas: unknown[];
};

/** A pista está na lista do script e ainda não tem traçado (para dizer "em preparação"
 *  só onde é verdade). */
export function emPreparacao(f: FicheiroPistas, jogo: string, pista: number | null): boolean {
  return pista !== null && Array.isArray(f.em_preparacao) && f.em_preparacao.some((p) => p.jogo === jogo && p.pista === pista)
    && tracadoDaPista(f, jogo, pista) === null;
}

const LON = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v) && Math.abs(v) <= 180;
const LAT = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v) && Math.abs(v) <= 85;
const EXTENSAO_MAX_M = 20_000;

/** As mesmas regras do script (`validar` em scripts/pistas_osm.py). */
export function tracadoValido(t: unknown): t is TracadoReal {
  if (typeof t !== "object" || t === null) return false;
  const r = t as Record<string, unknown>;
  if (typeof r.jogo !== "string" || !Number.isInteger(r.pista) || typeof r.nome !== "string") return false;
  if (typeof r.extraido_em !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(r.extraido_em)) return false;
  const osm = r.osm as { tipo?: unknown; ids?: unknown } | null;
  if (!osm || (osm.tipo !== "relation" && osm.tipo !== "way")) return false;
  if (!Array.isArray(osm.ids) || osm.ids.length < 1 || !osm.ids.every((i) => Number.isInteger(i) && i > 0)) return false;
  const ll = r.lonlat;
  if (!Array.isArray(ll) || ll.length < 10 || ll.length > 2000) return false;
  if (!ll.every((p) => Array.isArray(p) && p.length === 2 && LON(p[0]) && LAT(p[1]))) return false;
  const cs = r.curvas;
  if (!Array.isArray(cs) || cs.length > 60) return false;
  if (!cs.every((c) => Array.isArray(c) && c.length === 3 && Number.isInteger(c[0]) && c[0] >= 1 && c[0] <= 60 && LON(c[1]) && LAT(c[2]))) return false;
  if (new Set(cs.map((c) => c[0])).size !== cs.length) return false;
  // Uma pista cabe num quadrado de 20 km: pontos espalhados pelo mapa-mundo são um erro.
  const xy = projetar(ll as P[]);
  const xs = xy.map((p) => p[0]);
  const zs = xy.map((p) => p[1]);
  return Math.max(...xs) - Math.min(...xs) <= EXTENSAO_MAX_M && Math.max(...zs) - Math.min(...zs) <= EXTENSAO_MAX_M;
}

/** O traçado de uma pista, se o ficheiro o tiver e for válido. */
export function tracadoDaPista(f: FicheiroPistas, jogo: string, pista: number | null): TracadoReal | null {
  if (pista === null || !Array.isArray(f.pistas)) return null;
  const t = f.pistas.find((p) => tracadoValido(p) && p.jogo === jogo && p.pista === pista);
  return (t as TracadoReal | undefined) ?? null;
}

const R_TERRA = 6_371_008.8;

/** Graus → metros num plano local (equirretangular à volta do centro), x para leste e
 *  z para sul (z cresce para baixo, como no desenho). Erro desprezável numa pista. */
export function projetar(ll: P[], centro?: P): P[] {
  const [lon0, lat0] = centro ?? [
    ll.reduce((s, p) => s + p[0], 0) / ll.length,
    ll.reduce((s, p) => s + p[1], 0) / ll.length,
  ];
  const k = (Math.PI / 180) * R_TERRA;
  const c = Math.cos((lat0 * Math.PI) / 180);
  return ll.map((p) => [(p[0] - lon0) * k * c, -(p[1] - lat0) * k]);
}

function comprimentos(pts: P[], fechado: boolean): number[] {
  const acc = [0];
  for (let i = 1; i < pts.length; i++) acc.push(acc[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]));
  if (fechado) acc.push(acc[acc.length - 1] + Math.hypot(pts[0][0] - pts.at(-1)![0], pts[0][1] - pts.at(-1)![1]));
  return acc;
}

/** `n` pontos à mesma distância uns dos outros ao longo de uma volta fechada. */
export function reamostrar(pts: P[], n: number): P[] {
  const acc = comprimentos(pts, true);
  const total = acc.at(-1)!;
  const fora: P[] = [];
  let j = 0;
  for (let i = 0; i < n; i++) {
    const d = (total * i) / n;
    while (j < pts.length - 1 && acc[j + 1] < d) j++;
    const a = pts[j];
    const b = pts[(j + 1) % pts.length];
    const seg = acc[j + 1] - acc[j];
    const k = seg > 0 ? (d - acc[j]) / seg : 0;
    fora.push([a[0] + k * (b[0] - a[0]), a[1] + k * (b[1] - a[1])]);
  }
  return fora;
}

/** Semelhança (escala, rotação, espelho, translação) que leva um ponto do traçado real
 *  (metros, de `projetar`) para as coordenadas do jogo. Em números complexos:
 *  jogo = a·real + b, ou jogo = a·conj(real) + b se `espelho`. */
export type Alinhamento = { a: P; b: P; espelho: boolean; erro_m: number };

export function aplicar(al: Alinhamento, p: P): P {
  const [x, y] = al.espelho ? [p[0], -p[1]] : p;
  return [al.a[0] * x - al.a[1] * y + al.b[0], al.a[0] * y + al.a[1] * x + al.b[1]];
}

const N_ALINHAR = 256;

/** Alinha o traçado real com o desenhado pelo jogo, sem saber onde é a partida nem o
 *  sentido no traçado real: experimenta todos os começos, os dois sentidos e o espelho
 *  (o eixo z do jogo pode estar trocado face ao norte) e fica com o menor erro médio.
 *  Devolve null se nem o melhor encaixar: erro acima de 4 % do tamanho da pista ou escala
 *  longe de 1 (o jogo e o mapa estão os dois em metros), o que indica outra configuração da
 *  pista ou dados estranhos. */
export function alinhar(jogo: P[], realM: P[]): Alinhamento | null {
  if (jogo.length < 10 || realM.length < 10) return null;
  const J = reamostrar(jogo, N_ALINHAR);
  const R0 = reamostrar(realM, N_ALINHAR);
  const media = (v: P[]): P => [v.reduce((s, p) => s + p[0], 0) / v.length, v.reduce((s, p) => s + p[1], 0) / v.length];
  const mj = media(J);
  const jc = J.map((p): P => [p[0] - mj[0], p[1] - mj[1]]);
  const tamanho = Math.sqrt(jc.reduce((s, p) => s + p[0] ** 2 + p[1] ** 2, 0) / N_ALINHAR);
  let melhor: Alinhamento | null = null;
  for (const espelho of [false, true]) {
    const R1 = espelho ? R0.map((p): P => [p[0], -p[1]]) : R0;
    for (const sentido of [1, -1]) {
      const R = sentido === 1 ? R1 : [...R1].reverse();
      const mr = media(R);
      const rc = R.map((p): P => [p[0] - mr[0], p[1] - mr[1]]);
      const sr = rc.reduce((s, p) => s + p[0] ** 2 + p[1] ** 2, 0);
      if (sr <= 0) continue;
      for (let k = 0; k < N_ALINHAR; k++) {
        // a = Σ jogo·conj(real) / Σ |real|² (mínimos quadrados em complexos).
        let re = 0;
        let im = 0;
        for (let i = 0; i < N_ALINHAR; i++) {
          const r = rc[(i + k) % N_ALINHAR];
          const j = jc[i];
          re += j[0] * r[0] + j[1] * r[1];
          im += j[1] * r[0] - j[0] * r[1];
        }
        const a: P = [re / sr, im / sr];
        let e = 0;
        for (let i = 0; i < N_ALINHAR; i++) {
          const r = rc[(i + k) % N_ALINHAR];
          const dx = a[0] * r[0] - a[1] * r[1] - jc[i][0];
          const dy = a[0] * r[1] + a[1] * r[0] - jc[i][1];
          e += dx * dx + dy * dy;
        }
        const erro = Math.sqrt(e / N_ALINHAR);
        if (!melhor || erro < melhor.erro_m) {
          // b leva o centro do real (já espelhado, se for o caso) ao centro do jogo.
          const b: P = [mj[0] - (a[0] * mr[0] - a[1] * mr[1]), mj[1] - (a[0] * mr[1] + a[1] * mr[0])];
          melhor = { a, b, espelho, erro_m: erro };
        }
      }
    }
  }
  if (!melhor) return null;
  const escala = Math.hypot(melhor.a[0], melhor.a[1]);
  if (melhor.erro_m > 0.04 * tamanho || escala < 0.8 || escala > 1.25) return null;
  return melhor;
}

/** Zona de travagem de uma curva no desenho do jogo: o troço do contorno entre o ponto
 *  onde a travagem começa (`travagem_m`, distância desde a meta; se o piloto só levanta o
 *  pé, onde larga o acelerador) e a curva (o vértice, onde está o número). A distância de
 *  cada ponto conta-se ao longo do contorno a partir do primeiro ponto, que a app guarda
 *  logo depois da meta (normalmente a menos de 5 m, no máximo 80 m): a zona fica mais curta
 *  esse tanto e o comprimento do contorno não é exatamente a distância do jogo. Curvas sem
 *  número no mapa, travagens a mais de 400 m da curva ou depois dela ficam de fora. */
export function zonasTravagem(
  m: Mapa,
  medidas: { curva: number; travagem_m?: number | null }[],
): { n: number; pts: P[] }[] {
  const acc = comprimentos(m.pts, false);
  const zonas: { n: number; pts: P[] }[] = [];
  for (const md of medidas) {
    const c = m.curvas.find((x) => x[0] === md.curva);
    if (!c || typeof md.travagem_m !== "number" || !Number.isFinite(md.travagem_m) || md.travagem_m < 0) continue;
    let iv = 0;
    for (let i = 1; i < m.pts.length; i++) {
      if (Math.hypot(m.pts[i][0] - c[1], m.pts[i][1] - c[2]) < Math.hypot(m.pts[iv][0] - c[1], m.pts[iv][1] - c[2])) iv = i;
    }
    // Comprimento da travagem até ao vértice (com a volta pela meta, se a curva a cruzar).
    // Sem volta pela meta: a app só grava travagens dentro da própria volta. Casos que só
    // se explicam pelo desvio do primeiro ponto (até 80 m depois da meta) ficam de fora.
    const comp = acc[iv] - md.travagem_m;
    if (!(comp > 0 && comp <= 400)) continue;
    const pts: P[] = [];
    for (let i = iv, d = 0; ; ) {
      pts.unshift(m.pts[i]);
      if (d >= comp || pts.length > m.pts.length) break;
      const ant = (i - 1 + m.pts.length) % m.pts.length;
      d += Math.hypot(m.pts[i][0] - m.pts[ant][0], m.pts[i][1] - m.pts[ant][1]);
      i = ant;
    }
    if (pts.length >= 2) zonas.push({ n: md.curva, pts });
  }
  return zonas;
}

/** Numeração real de cada curva do jogo: a curva numerada no OpenStreetMap mais perto,
 *  depois de alinhados os mapas, se estiver a menos de `raio` metros e nenhuma outra curva
 *  do jogo a quiser também. Curvas sem par ficam de fora (não se adivinha). */
export function numeracaoReal(m: Mapa, real: TracadoReal, al: Alinhamento, raio = 60): Map<number, number> {
  if (real.curvas.length === 0) return new Map();
  const centro: P = [
    real.lonlat.reduce((s, p) => s + p[0], 0) / real.lonlat.length,
    real.lonlat.reduce((s, p) => s + p[1], 0) / real.lonlat.length,
  ];
  const reais = projetar(real.curvas.map((c): P => [c[1], c[2]]), centro).map((p, i) => ({ n: real.curvas[i][0], xy: aplicar(al, p) }));
  const pares = new Map<number, number>();
  const usadas = new Map<number, number>();
  for (const c of m.curvas) {
    let melhor: { n: number; d: number } | null = null;
    for (const r of reais) {
      const d = Math.hypot(r.xy[0] - c[1], r.xy[1] - c[2]);
      if (d <= raio && (!melhor || d < melhor.d)) melhor = { n: r.n, d };
    }
    if (!melhor) continue;
    usadas.set(melhor.n, (usadas.get(melhor.n) ?? 0) + 1);
    pares.set(c[0], melhor.n);
  }
  for (const [jogo, r] of [...pares]) if ((usadas.get(r) ?? 0) > 1) pares.delete(jogo);
  return pares;
}

/** O contorno real nas coordenadas do jogo (para desenhar por baixo do traçado do jogo). */
export function realNoJogo(real: TracadoReal, al: Alinhamento): P[] {
  return projetar(real.lonlat).map((p) => aplicar(al, p));
}
