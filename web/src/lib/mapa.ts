/** Mapa da pista: o contorno desenhado com as posições que o jogo publica e as curvas. */

export type Mapa = { pts: [number, number][]; curvas: [number, number, number][] };

type VoltaMapa = { numero: number; valida: boolean; tempo_ms: number | null; mapa: unknown };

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
    linha,
    contorno: linha(m.pts),
    partida: P(m.pts[0][0], m.pts[0][1]),
    curvas: [...m.curvas].sort((a, b) => a[0] - b[0]).map((c) => ({ n: c[0], xy: P(c[1], c[2]) })),
  };
}
