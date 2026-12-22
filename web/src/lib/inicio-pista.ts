/** Traçado da pista da página inicial em SVG (viewBox 0 0 1000 1000), a partir do traçado
 *  real (OpenStreetMap). Funções puras: os testes correm no Node sem o Next. */
import { projetar, reamostrar } from "./pista-real.ts";

type P = [number, number];

/** `d` de um <path> fechado: o contorno centrado e à escala da caixa, sem deformar. */
export function caminhoSvg(lonlat: P[], pontos = 360, lado = 1000, margem = 40): string | null {
  if (lonlat.length < 3) return null;
  const pts = reamostrar(projetar(lonlat), pontos);
  const xs = pts.map((p) => p[0]);
  const ys = pts.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const larg = x1 - x0;
  const alt = y1 - y0;
  if (!(larg > 0) || !(alt > 0)) return null;
  const k = (lado - 2 * margem) / Math.max(larg, alt);
  const dx = (lado - larg * k) / 2 - x0 * k;
  const dy = (lado - alt * k) / 2 - y0 * k;
  const r = (v: number) => Math.round(v * 10) / 10;
  return pts.map((p, i) => `${i ? "L" : "M"}${r(p[0] * k + dx)} ${r(p[1] * k + dy)}`).join("") + "Z";
}
