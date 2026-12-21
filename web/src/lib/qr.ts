// QR dos cartões (4.3): gerado no servidor com a biblioteca qrcode-generator (sem dependências
// e sem serviços de terceiros). Devolve um SVG em data URI, para pôr numa <img> do cartão.
import qrcode from "qrcode-generator";

/** Matriz do QR (true = módulo escuro), com correção de erros M. */
export function matrizQr(texto: string): boolean[][] {
  if (texto.length === 0 || texto.length > 500) throw new Error("qr: texto inválido");
  const q = qrcode(0, "M");
  q.addData(texto, "Byte");
  q.make();
  const n = q.getModuleCount();
  return Array.from({ length: n }, (_, r) => Array.from({ length: n }, (_, c) => q.isDark(r, c)));
}

/** SVG do QR (com a margem de 4 módulos que a norma pede), em data URI. */
export function qrSvgDataUri(texto: string, cor = "#000000", fundo = "#ffffff"): string {
  if (!/^#[0-9a-fA-F]{6}$/.test(cor) || !/^#[0-9a-fA-F]{6}$/.test(fundo)) throw new Error("qr: cor inválida");
  const m = matrizQr(texto);
  const n = m.length;
  const margem = 4;
  const lado = n + margem * 2;
  let d = "";
  for (let r = 0; r < n; r++) for (let c = 0; c < n; c++) if (m[r][c]) d += `M${c + margem} ${r + margem}h1v1h-1z`;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${lado} ${lado}" shape-rendering="crispEdges">`
    + `<rect width="${lado}" height="${lado}" fill="${fundo}"/><path d="${d}" fill="${cor}"/></svg>`;
  return `data:image/svg+xml;base64,${Buffer.from(svg).toString("base64")}`;
}
