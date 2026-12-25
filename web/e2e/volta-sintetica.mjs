// Voltas SINTÉTICAS com telemetria, para os testes do modo avançado: uma simulação simples (um
// ponto com travagem, curva e aceleração) numa pista com a forma e o comprimento de Sakhir. Não
// são voltas de ninguém nem servem de referência: só para ter ficheiros LMLAP realistas.

import { readFileSync } from "node:fs";
import { zstdCompressSync } from "node:zlib";

export const COMPRIMENTO = 5412;
/** Metros da meta ao meio de cada curva, velocidade mínima (km/h) e volante (−1 a 1). Curvas a
 *  fundo com `null`: contam para o volante e para o mapa, mas não se trava. Oito travagens. */
const CURVAS = [
  { n: 1, d: 602, kmh: 76, vol: 0.62 }, { n: 2, d: 712, kmh: 148, vol: -0.34 }, { n: 3, d: 830, kmh: null, vol: 0.14 },
  { n: 4, d: 1402, kmh: 104, vol: 0.5 }, { n: 5, d: 1694, kmh: 232, vol: -0.2 }, { n: 6, d: 1794, kmh: 208, vol: 0.27 },
  { n: 7, d: 1886, kmh: null, vol: -0.2 }, { n: 8, d: 2146, kmh: 72, vol: 0.66 }, { n: 9, d: 2492, kmh: 198, vol: -0.22 },
  { n: 10, d: 2616, kmh: 70, vol: -0.7 }, { n: 11, d: 3338, kmh: 146, vol: -0.36 }, { n: 12, d: 3660, kmh: null, vol: 0.18 },
  { n: 13, d: 4008, kmh: 124, vol: 0.42 }, { n: 14, d: 4800, kmh: 116, vol: 0.46 }, { n: 15, d: 4892, kmh: 188, vol: 0.2 },
];
const MUDANCAS = [0, 78, 108, 142, 178, 214, 252, 290]; // km/h a partir dos quais entra cada uma

/** Uma volta. `mexer`: por curva, o que muda face à volta base: `antes` (m que trava mais cedo),
 *  `kmh` (velocidade mínima a mais ou a menos) e `tarde` (m que acelera mais tarde). `motor`:
 *  multiplicador da aceleração. `corte`: [de, ate] sem amostras. `vol: false`: sem volante. */
export function simular({ mexer = {}, motor = 1, hz = 60, corte = null, vol = true, ruido = 0 } = {}) {
  const N = COMPRIMENTO;
  const curvas = CURVAS.map((c) => ({ ...c, ...(c.kmh === null ? {} : { kmh: c.kmh + (mexer[c.n]?.kmh ?? 0) }), antes: mexer[c.n]?.antes ?? 0, tarde: mexer[c.n]?.tarde ?? 0 }));
  const limite = new Float64Array(N + 1).fill(Infinity);
  const travao = new Float64Array(N + 1);
  const pe = new Float64Array(N + 1).fill(1);
  for (const c of curvas) {
    if (c.kmh === null) continue;
    const v = c.kmh / 3.6;
    const meio = c.kmh > 150 ? 8 : 14;
    for (let d = c.d - meio; d <= c.d + meio + c.tarde; d++) limite[d] = Math.min(limite[d], v);
    // A travar, de trás para a frente; quem trava mais cedo trava com menos força.
    let u = v;
    for (let d = c.d - meio - 1; d > 0 && u < 96; d--) {
      const a = (14 + 0.42 * u) / (1 + c.antes / 92);
      u = Math.sqrt(u * u + 2 * a);
      limite[d] = Math.min(limite[d], u);
    }
    for (let d = c.d - meio; d < Math.min(c.d + meio + c.tarde + 34, N); d++) {
      const k = (d - (c.d + meio * 0.2 + c.tarde)) / 34;
      pe[d] = Math.min(pe[d], c.kmh > 190 ? 0.55 + Math.max(0, k) : Math.max(0, Math.min(1, k)));
    }
  }
  // Para a frente: acelera o que o motor dá, até ao limite. Duas passagens para fechar a volta.
  const v = new Float64Array(N + 1);
  let u = 80;
  for (let volta = 0; volta < 2; volta++) {
    for (let d = 0; d <= N; d++) {
      const a = 12.2 * motor * (1 - (u / 92) ** 2) * pe[d];
      const livre = Math.sqrt(Math.max(u * u + 2 * a, 1));
      const alvo = limite[d];
      travao[d] = alvo < u - 0.02 ? Math.min(1, (u * u - alvo * alvo) / 2 / (13 + 0.4 * u)) : 0;
      u = Math.min(livre, alvo);
      v[d] = u;
    }
  }
  const s = [];
  let [d, t] = [0, 0];
  const dt = 1000 / hz;
  while (d <= N) {
    const i = Math.min(Math.floor(d), N);
    const kmh = v[i] * 3.6;
    const trava = travao[i] > 0.08;
    const direcao = curvas.reduce((x, c) => x + c.vol * Math.exp(-(((d - c.d) / (c.kmh === null || c.kmh > 150 ? 48 : 34)) ** 2)), 0);
    const treme = ruido ? Math.sin(d / 7.3) * ruido : 0;
    if (!corte || d < corte[0] || d > corte[1]) {
      s.push({
        d, t: Math.round(t), kmh: kmh + treme, acel: trava ? 0 : pe[i], trav: trava ? Math.min(1, travao[i] * 1.05) : 0,
        vol: vol ? Math.max(-1, Math.min(1, direcao + treme / 60)) : 0, mudanca: MUDANCAS.reduce((m, x, k) => (kmh >= x ? k + 1 : m), 1),
      });
    }
    d += v[i] * (dt / 1000);
    t += dt;
  }
  const tempoMs = Math.round(t - dt + ((N - (d - v[N] * (dt / 1000))) / v[N]) * 1000);
  return { amostras: s, tempoMs, medidas: medir(s, curvas) };
}

/** Travagem, mínima e acelerador a fundo de cada curva, como a app os manda (corner_metrics). */
function medir(s, curvas) {
  return curvas.filter((c) => c.kmh !== null).flatMap((c) => {
    const i = s.findIndex((x) => x.d >= c.d);
    if (i < 0) return [];
    let a = i;
    while (a > 0 && s[a].trav < 0.1 && s[a].d > c.d - 40) a--;
    while (a > 0 && s[a - 1].trav >= 0.1) a--;
    const f = s.findIndex((x, k) => k > i && x.acel >= 0.9);
    return f < 0 ? [] : [{ curva: c.n, travagem_m: Math.round(s[a].d), vmin_kmh: Math.round(s[i].kmh), aceleracao_m: Math.round(s[f].d) }];
  });
}

/** O ficheiro da volta no formato da app (LMLAP v1, zstd). */
export function ficheiro({ amostras: s, tempoMs }, { numero = 1, valida = true, boxes = false, comprimentoM = COMPRIMENTO } = {}) {
  const n = s.length;
  const b = Buffer.alloc(22 + n * 14);
  b.write("LMLAP", 0, "latin1");
  b[5] = 1;
  b[6] = numero;
  b.writeUInt32LE(tempoMs, 7);
  b[11] = (valida ? 1 : 0) | (boxes ? 2 : 0);
  b.writeFloatLE(comprimentoM, 14);
  b.writeUInt32LE(n, 18);
  let o = 22;
  for (const x of s) o = b.writeFloatLE(x.d, o);
  s.forEach((x, i) => (o = b.writeUInt32LE(x.t - (i ? s[i - 1].t : 0), o)));
  for (const x of s) o = b.writeUInt16LE(Math.round(x.kmh * 100), o);
  for (const x of s) b[o++] = Math.round(x.acel * 255);
  for (const x of s) b[o++] = Math.round(x.trav * 255);
  for (const x of s) o = b.writeInt8(Math.round(x.vol * 127), o);
  for (const x of s) o = b.writeInt8(x.mudanca, o);
  return zstdCompressSync(b);
}

/** O mapa como a app o manda (um ponto a cada 10 m a partir de `inicio`), com o traçado do
 *  OpenStreetMap que já está no site. `todas`: também as curvas feitas a fundo, como nas sessões
 *  com os números oficiais do circuito. */
export function mapa({ todas = false, inicio = 37 } = {}) {
  const { pistas } = JSON.parse(readFileSync(new URL("../public/dados/pistas-osm.json", import.meta.url), "utf8"));
  const { lonlat } = pistas.find((p) => p.jogo === "f1-25" && p.pista === 3);
  const [lon0, lat0] = lonlat[0];
  const P = lonlat.map(([lon, lat]) => [(lon - lon0) * 111_320 * Math.cos((lat0 * Math.PI) / 180), -(lat - lat0) * 110_540]);
  const acc = [0];
  P.forEach((p, i) => acc.push(acc[i] + Math.hypot(P[(i + 1) % P.length][0] - p[0], P[(i + 1) % P.length][1] - p[1])));
  const total = acc[P.length];
  // A linha do OpenStreetMap começa na curva 13; a meta fica 600 m antes da curva 1.
  const em = (d) => {
    const x = ((d / COMPRIMENTO) * total + 1390) % total;
    const i = acc.findIndex((a, k) => k > 0 && a >= x) - 1;
    const k = (x - acc[i]) / (acc[i + 1] - acc[i] || 1);
    const [p, q] = [P[i], P[(i + 1) % P.length]];
    return [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k].map((v) => Math.round(v * 10) / 10);
  };
  return {
    pts: Array.from({ length: Math.floor((COMPRIMENTO - 40) / 10) }, (_, i) => em(inicio + i * 10)),
    curvas: CURVAS.filter((c) => todas || c.kmh !== null).map((c) => [c.n, ...em(c.d)]),
  };
}
