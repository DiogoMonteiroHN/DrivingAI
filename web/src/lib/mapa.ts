/** Mapa da pista: o contorno desenhado com as posições que o jogo publica e as curvas. */

export type Mapa = { pts: [number, number][]; curvas: [number, number, number][] };

type VoltaMapa = { numero: number; valida: boolean; tempo_ms: number | null; mapa?: unknown };

const num = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v) && Math.abs(v) <= 100_000;

/** As mesmas regras da base de dados (volta a verificar-se aqui: nada estranho no ecrã). */
export function mapaValido(m: unknown): m is Mapa {
  if (typeof m !== "object" || m === null) return false;
  const { pts, curvas } = m as { pts?: unknown; curvas?: unknown };
  if (!Array.isArray(pts) || pts.length < 10 || pts.length > 2000) return false;
  if (!pts.every((p) => Array.isArray(p) && p.length === 2 && num(p[0]) && num(p[1]))) return false;
  if (!Array.isArray(curvas) || curvas.length > 60) return false;
  const ok = curvas.every(
    (c) => Array.isArray(c) && c.length === 3 && Number.isInteger(c[0]) && c[0] >= 1 && c[0] <= 60 && num(c[1]) && num(c[2]),
  );
  return ok && new Set(curvas.map((c) => c[0])).size === curvas.length;
}

/** O mapa a mostrar: o da melhor volta válida que o tem; senão o da volta mais recente. */
export function escolherMapa(voltas: VoltaMapa[]): { mapa: Mapa; volta: number } | null {
  const com = voltas.filter((v) => mapaValido(v.mapa));
  if (com.length === 0) return null;
  const validas = com.filter((v) => v.valida && v.tempo_ms && v.tempo_ms > 0);
  const v = validas.length
    ? validas.reduce((a, b) => ((b.tempo_ms as number) < (a.tempo_ms as number) ? b : a))
    : com.reduce((a, b) => (b.numero > a.numero ? b : a));
  return { mapa: v.mapa as Mapa, volta: v.numero };
}

/** Metros ao longo do contorno, do primeiro ponto até cada um (a app põe um a cada 10 m de volta). */
export function aoLongo(pts: Mapa["pts"]): number[] {
  const acc = [0];
  for (let i = 1; i < pts.length; i++) acc.push(acc[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]));
  return acc;
}

/** O ponto do contorno mais perto de um sítio da pista (o índice). */
export function pontoPerto(pts: Mapa["pts"], x: number, z: number): number {
  let [menor, perto] = [Infinity, 0];
  pts.forEach((p, i) => {
    const d = Math.hypot(p[0] - x, p[1] - z);
    if (d < menor) [menor, perto] = [d, i];
  });
  return perto;
}

/** A app numerou as curvas desta sessão com os números oficiais do circuito? Só ela o sabe:
 *  escreve `condicoes.curvas = "oficiais"` nas sessões do F1 25 em pistas com tabela
 *  (`scripts/curvas_oficiais.py`). As sessões antigas, os outros jogos e tudo o que não for
 *  exatamente isso contam as curvas que a app encontrou (1, 2, 3… pela ordem na volta). */
export function numerosOficiais(jogo: unknown, condicoes: unknown): boolean {
  if (jogo !== "f1-25" || typeof condicoes !== "object" || condicoes === null || Array.isArray(condicoes)) return false;
  return Object.hasOwn(condicoes, "curvas") && (condicoes as { curvas?: unknown }).curvas === "oficiais";
}

/** Coordenadas do desenho (0 a `lado`, com margem), x para a direita e z para baixo, como
 *  no ecrã ao vivo. Mantém a proporção da pista. `extras` (ex.: o contorno real alinhado)
 *  entram no enquadramento; `linha` passa qualquer lista de pontos para o desenho. */
export function desenho(m: Mapa, lado = 1000, margem = 60, extras: [number, number][][] = []) {
  const todos = [m.pts, ...extras].flat();
  const xs = todos.map((p) => p[0]);
  const zs = todos.map((p) => p[1]);
  const [x0, x1, z0, z1] = [Math.min(...xs), Math.max(...xs), Math.min(...zs), Math.max(...zs)];
  const esc = (lado - 2 * margem) / Math.max(x1 - x0, z1 - z0, 1);
  const largura = Math.round((x1 - x0) * esc + 2 * margem);
  const altura = Math.round((z1 - z0) * esc + 2 * margem);
  const P = (x: number, z: number): [number, number] => [
    Math.round(((x - x0) * esc + margem) * 10) / 10,
    Math.round(((z - z0) * esc + margem) * 10) / 10,
  ];
  const linha = (pts: [number, number][]) => pts.map((p) => P(p[0], p[1]).join(",")).join(" ");
  return {
    largura,
    altura,
    pontos: m.pts.map((p) => P(p[0], p[1])),
    linha,
    contorno: linha(m.pts),
    partida: P(m.pts[0][0], m.pts[0][1]),
    curvas: [...m.curvas].sort((a, b) => a[0] - b[0]).map((c) => ({ n: c[0], xy: P(c[1], c[2]) })),
  };
}

/** Tamanhos dos números no desenho (unidades do viewBox, 1000 de lado): a caixa das curvas em
 *  destaque, o lugar que ocupa cada uma das outras e as letras. */
export type TamanhoNumeros = { caixa: number; letra: number; outra: number; letraOutra: number };
/** No computador, onde o desenho tem até 672 px de largura. */
export const NUMEROS_LARGO: TamanhoNumeros = { caixa: 44, letra: 26, outra: 34, letraOutra: 22 };
/** No telemóvel (390 px) o desenho fica com uns 324 px de largura e no máximo 576 de altura:
 *  caixas de 23 px no ecrã, para se lerem. Numa pista alta e estreita já não encolhe tanto. */
export function numerosEstreito(d: { largura: number; altura: number }): TamanhoNumeros {
  const caixa = Math.round(23 / Math.min(324 / d.largura, 576 / d.altura));
  return { caixa, letra: caixa * 0.63, outra: caixa * 0.8, letraOutra: caixa * 0.58 };
}

export type NumeroNoMapa = {
  n: number;
  /** A curva, em cima do traçado. */
  xy: [number, number];
  /** O centro do número: em cima da curva ou, se não couber, ao lado (com um traço até lá). */
  em: [number, number];
  destaque: boolean;
};

/** Onde pôr o número de cada curva sem os sobrepor (a 1 e a 2 podem estar a 30 m). As curvas em
 *  destaque ficam em cima do traçado, com caixa; as outras ao lado, para não o taparem. Quem já
 *  não couber em cima vai para o sítio livre mais perto, de preferência fora do traçado. */
export function colocarNumeros(
  d: { largura: number; altura: number; pontos: [number, number][]; curvas: { n: number; xy: [number, number] }[] },
  destaque: (n: number) => boolean,
  t: TamanhoNumeros,
): NumeroNoMapa[] {
  const postos: { x: number; y: number; m: number }[] = [];
  const pontos = d.curvas.map((c) => c.xy);
  const livre = (x: number, y: number, m: number) =>
    x >= m && y >= m && x <= d.largura - m && y <= d.altura - m
    && postos.every((p) => Math.abs(p.x - x) >= p.m + m || Math.abs(p.y - y) >= p.m + m);
  const tapa = (lista: [number, number][], x: number, y: number, m: number) =>
    lista.filter((p) => Math.abs(p[0] - x) < m && Math.abs(p[1] - y) < m).length;
  const lugar = ([cx, cy]: [number, number], emCima: boolean, m: number): [number, number] => {
    if (emCima && livre(cx, cy, m)) return [cx, cy];
    let melhor: { x: number; y: number; custo: number } | null = null;
    for (let r = m + 6; r <= m * 6; r += m / 3) {
      for (let i = 0; i < 24; i++) {
        const x = cx + r * Math.cos((i * Math.PI) / 12);
        const y = cy + r * Math.sin((i * Math.PI) / 12);
        if (!livre(x, y, m)) continue;
        // Tapar o traçado custa como ficar mais longe; tapar outra curva, ainda mais.
        const custo = r + (tapa(d.pontos, x, y, m + 6) > 0 ? 3 * m : 0) + 4 * m * tapa(pontos, x, y, m);
        if (!melhor || custo < melhor.custo) melhor = { x, y, custo };
      }
    }
    return melhor ? [Math.round(melhor.x * 10) / 10, Math.round(melhor.y * 10) / 10] : [cx, cy];
  };
  const out = [...d.curvas]
    .sort((a, b) => Number(destaque(b.n)) - Number(destaque(a.n)) || a.n - b.n)
    .map((c) => {
      const forte = destaque(c.n);
      const m = (forte ? t.caixa : t.outra) / 2;
      const em = lugar(c.xy, forte, m);
      postos.push({ x: em[0], y: em[1], m });
      return { n: c.n, xy: c.xy, em, destaque: forte };
    });
  return out.sort((a, b) => a.n - b.n);
}
