// Extras SINTÉTICOS da volta (docs/formatos/EXTRAS-DA-VOLTA.md), para os testes do modo avançado: o
// ficheiro LMEXT, a linha do carro e o quadro dos concorrentes, feitos a partir das voltas simuladas de
// volta-sintetica.mjs. Contas simples para ter números plausíveis: não são dados de ninguém, nem do jogo.

import { zstdCompressSync } from "node:zlib";
import { COMPRIMENTO } from "./volta-sintetica.mjs";

const [NR, NL] = [Math.floor(COMPRIMENTO / 5) + 1, Math.floor(COMPRIMENTO / 20) + 1];
/** Velocidade (km/h) a que cada mudança chega às 11 800 rpm. */
const TOPO_MUDANCA = [78, 108, 142, 178, 214, 252, 290, 335];
const RPM_TOPO = 11_800;
const RPM_LIMITE = 12_000;

/** Segura a 4.ª mudança 60 m a mais depois da curva 10: o motor fica no limitador. Muda a volta. */
export function seguraMudanca(volta, { mudanca = 4, depoisDe = 2650, m = 60 } = {}) {
  const i = volta.amostras.findIndex((x) => x.d > depoisDe && x.mudanca === mudanca + 1);
  if (i < 0) return volta;
  const ate = volta.amostras[i].d + m;
  return { ...volta, amostras: volta.amostras.map((x) => (x.d >= volta.amostras[i].d && x.d < ate ? { ...x, mudanca } : x)) };
}

/** As amostras nos pontos k × passo. `degraus`: o valor da mais próxima. */
function naGrelha(s, n, passo, f, degraus = false) {
  let i = 0;
  return Array.from({ length: n }, (_, k) => {
    const d = k * passo;
    while (i < s.length - 2 && s[i + 1].d < d) i++;
    const [a, b] = [s[i], s[i + 1]];
    const x = Math.min(Math.max((d - a.d) / (b.d - a.d || 1), 0), 1);
    return degraus ? f(x < 0.5 ? a : b) : f(a) + (f(b) - f(a)) * x;
  });
}

const rpmDe = (x) => Math.max(4200, Math.min(RPM_LIMITE, (RPM_TOPO * x.kmh) / TOPO_MUDANCA[Math.max(x.mudanca, 1) - 1]));
/** Um valor que vai atrás de outro: aquece com `quente` e arrefece sozinho. */
function inercia(n, inicio, passo) {
  let v = inicio;
  return Array.from({ length: n }, (_, k) => (v = passo(v, k)));
}

/** Os canais de uma volta. `calor`: °C a mais em tudo (volta a volta). `modelo`: 2026 tem asa ativa e
 *  modo de ultrapassagem; 2025 tem DRS. */
export function canais(volta, { calor = 0, modelo = 2026 } = {}) {
  const s = volta.amostras;
  const v = naGrelha(s, NR, 5, (x) => x.kmh);
  const ac = naGrelha(s, NR, 5, (x) => x.acel);
  const tr = naGrelha(s, NR, 5, (x) => x.trav);
  const vol = naGrelha(s, NR, 5, (x) => x.vol);
  const reta = v.map((x, k) => (x > 235 && Math.abs(vol[k]) < 0.08 && ac[k] > 0.9 ? 1 : 0));
  let energia = 3600;
  const ers = v.map((_, k) => (energia = Math.max(300, Math.min(4000, energia + (tr[k] > 0.1 ? 16 : ac[k] > 0.9 && k % 1000 < 620 ? -4.2 : 0.5)))));
  const lento = (f) => Array.from({ length: NL }, (_, k) => f(k * 4));
  const carga = lento((k) => Math.abs(vol[k] ?? 0) * (v[k] ?? 0) / 100);
  const lado = lento((k) => vol[k] ?? 0);
  const travar = lento((k) => Math.max(...tr.slice(k, k + 4), 0) * (v[k] ?? 0));
  // RL, RR, FL, FR: as da frente travam mais, as de fora aquecem mais.
  const rodas = [[0, 1, 0.55], [0, -1, 0.55], [1, 1, 1], [1, -1, 1]];
  return {
    rpm: naGrelha(s, NR, 5, rpmDe).map(Math.round),
    g_lat: v.map((x, k) => (vol[k] * x) / 60), g_long: tr.map((x, k) => ac[k] * 0.9 - x * 4.2),
    ers_kj: ers.map(Math.round), ers_modo: ac.map((x) => (x > 0.9 ? 2 : 1)),
    ice_kw: ac.map((x) => x * 398), mguk_kw: ac.map((x, k) => (tr[k] > 0.1 ? -190 : x > 0.9 ? 318 : 0)),
    ...(modelo === 2026 ? { aero: reta, ultrapassagem: reta.map((x, k) => (x && k < 120 ? 1 : 0)) } : { drs: reta }),
    motor_c: inercia(NL, 104 + calor, (x, k) => x + ((108 + calor + (v[k * 4] < 120 ? 6 : 0)) - x) * 0.03).map(Math.round),
    pneu_sup_c: rodas.map(([f, sinal]) => inercia(NL, 88 + calor, (x, k) => x + (90 + calor + f * 3 + carga[k] * (lado[k] * sinal > 0 ? 24 : 10) - x) * 0.25).map(Math.round)),
    pneu_int_c: rodas.map(([f, sinal]) => inercia(NL, 92 + calor, (x, k) => x + (94 + calor + f * 2 + carga[k] * (lado[k] * sinal > 0 ? 9 : 4) - x) * 0.03).map(Math.round)),
    travao_c: rodas.map(([, sinal, peso]) => inercia(NL, 420, (x, k) => x + (travar[k] > 20 ? travar[k] * 0.42 * peso + sinal * 4 : -(x - 300) * 0.045)).map((x) => Math.round(Math.min(x, 1050)))),
    pressao_psi: rodas.map(([f]) => inercia(NL, f ? 22.6 : 21.4, (x) => x + ((f ? 23.6 : 22.3) + calor / 20 - x) * 0.012)),
  };
}

const TIPO = {
  rpm: ["u16", 1], g_lat: ["i16", 100], g_long: ["i16", 100], ers_kj: ["u16", 1], ers_modo: ["u8", 1], ice_kw: ["i16", 10], mguk_kw: ["i16", 10],
  drs: ["u8", 1], aero: ["u8", 1], ultrapassagem: ["u8", 1], motor_c: ["u8", 1], pneu_sup_c: ["u8", 1], pneu_int_c: ["u8", 1], travao_c: ["u16", 1], pressao_psi: ["u16", 100],
};
const BYTES = { u8: 1, i8: 1, u16: 2, i16: 2, u32: 4 };
const AUSENTE = { u8: 0xff, i8: -128, u16: 0xffff, i16: -32768, u32: 0xffffffff };
function coluna(valores, [tipo, por]) {
  const [n, b] = [BYTES[tipo], Buffer.alloc(valores.length * BYTES[tipo])];
  let antes = 0;
  valores.forEach((v, i) => {
    const x = v === null ? AUSENTE[tipo] : Math.round(v * por);
    if (n === 1) return tipo === "i8" ? b.writeInt8(x, i) : b.writeUInt8(x, i);
    const modulo = 2 ** (8 * n);
    b.writeUIntLE((((x - antes) % modulo) + modulo) % modulo, i * n, n);
    antes = x;
  });
  return b;
}

/** O ficheiro de uma volta. `rivais`: [{ carro, volta, papeis, estado, de: volta simulada }]. */
export function ficheiroExtras(volta, { numero, rivais = [], ...opcoes }) {
  const c = canais(volta, opcoes);
  const nomes = Object.keys(TIPO);
  const cab = Buffer.alloc(18);
  cab.write("LMEXT", 0, "latin1");
  cab[5] = 1;
  cab[6] = numero;
  cab.writeUInt32LE(volta.tempoMs, 7);
  cab.writeUInt16LE(COMPRIMENTO, 11);
  cab[13] = 5;
  cab[14] = 20;
  cab.writeUInt16LE(nomes.reduce((m, k, i) => m | (c[k] ? 1 << i : 0), 0), 15);
  cab[17] = rivais.length;
  const partes = [cab];
  for (const k of nomes) if (c[k]) for (const x of Array.isArray(c[k][0]) ? c[k] : [c[k]]) partes.push(coluna(x, TIPO[k]));
  for (const r of [...rivais].sort((a, b) => a.carro - b.carro || a.volta - b.volta)) {
    const h = Buffer.from([r.carro, r.volta, r.papeis, r.estado ?? 0, 0, 0, 0, 0]);
    h.writeUInt32LE(r.de.tempoMs, 4);
    const s = r.de.amostras;
    partes.push(h, coluna(naGrelha(s, NR, 5, (x) => x.t), ["u32", 1]), coluna(naGrelha(s, NR, 5, (x) => x.kmh), ["u16", 1]),
      coluna(naGrelha(s, NR, 5, (x) => x.acel), ["u8", 200]), coluna(naGrelha(s, NR, 5, (x) => x.trav), ["u8", 200]),
      coluna(naGrelha(s, NR, 5, (x) => x.mudanca, true), ["i8", 1]));
  }
  return zstdCompressSync(Buffer.concat(partes));
}

/** A linha do carro (`lap_extras.carro`) da volta `n`. `dano`: % na asa da frente no fim. `trocou`: entrou e
 *  saiu das boxes nesta volta, com pneus novos. */
export function linhaDoCarro(volta, { numero: n, dano = 0, trocou = false, ...opcoes }) {
  const c = canais(volta, opcoes);
  const desg = (k) => [1.31, 1.36, 1.62, 1.55].map((x) => Math.round(x * k * 100) / 100);
  const comum = { comp: 17, comp_real: 19, bolhas: [0, 0, 0, 0], asa_fd: 0, asa_t: 0, fundo: 0, difusor: 0, lateral: 0, caixa: 2, motor: 1, ice: 12, mguk: 7, es: 5, ce: 6, tc: 9, avarias: 0 };
  const maior = (l) => Math.max(...l);
  return {
    v: 1, boxes: trocou,
    ini: { ...comum, idade: n, comb_kg: 62 - n * 1.4, ers_mj: 3.6, desg: desg(n), trav: [0, 0, 1, 1], asa_fe: 0 },
    fim: { ...comum, idade: n + 1, comb_kg: 60.6 - n * 1.4, ers_mj: c.ers_kj.at(-1) / 1000, desg: desg(n + 1), trav: [0, 0, 1, 1], asa_fe: dano, ice: 13, ...(trocou ? { comp: 18, comp_real: 17, idade: 1, desg: desg(1) } : {}) },
    ers_gasto_mj: 3.35, ers_mguk_mj: 2.64, rpm_max: maior(c.rpm), motor_max_c: maior(c.motor_c),
    pneu_max_c: c.pneu_int_c.map(maior), travao_max_c: c.travao_c.map(maior),
  };
}

const EQUIPAS = [478, 477, 479, 480, 481, 482, 483, 484, 485, 486];
/** O quadro de uma corrida de 20 carros e `voltas` voltas, com as posições tiradas dos tempos. O piloto é
 *  o carro 1; as primeiras voltas dele são as que forem dadas em `meus` (ms). */
export function quadro({ voltas = 14, meus = [], final = true } = {}) {
  // Um baralho fixo: os mesmos números em todas as corridas.
  let semente = 7;
  const sorte = () => (semente = (semente * 48_271) % 2_147_483_647) / 2_147_483_647;
  const carros = Array.from({ length: 20 }, (_, i) => {
    const forca = i === 0 ? 7 : i;
    const desistiu = i === 19;
    const n = desistiu ? 6 : i === 18 && final ? voltas - 1 : voltas;
    const paragem = i === 9 || i === 14 ? null : 6 + (i % 4);
    let [meta, box, idade] = [0, 0, 0];
    const v = { t: [], s1: [], s2: [], s3: [], ok: [], meta: [], pos: [], comp: [], idade: [], box: [], pen: [] };
    for (let k = 0; k < n; k++) {
      const parou = k === paragem;
      const t = (i === 0 && meus[k]) || Math.round(92_400 + forca * 95 + (k === 0 ? 4200 + forca * 260 : 0) + k * 24 + sorte() * 520 + (parou ? 21_500 : 0));
      const [s1, s2] = [Math.round(t * 0.322), Math.round(t * 0.411)];
      if (parou) box++;
      idade = paragem !== null && k === paragem + 1 ? 1 : idade + 1;
      meta += t;
      for (const [chave, x] of Object.entries({
        t, s1, s2, s3: t - s1 - s2, ok: i === 6 && k === 4 ? 0 : 1, meta, pos: 0, comp: paragem !== null && k > paragem ? 18 : i % 3 === 2 ? 16 : 17, idade, box, pen: i === 8 ? 5 : 0,
      })) v[chave].push(x);
    }
    const ia = i > 11;
    return {
      carro: i, ia, ...(i === 0 ? { eu: true } : {}), equipa: EQUIPAS[i % 10], ...(ia ? { piloto: 100 + i, numero: 30 + i } : {}),
      grelha: ((i + 4) % 20) + 1, pos: 0, estado: desistiu ? 7 : final ? 3 : 2, paragens: box, pen_s: i === 8 ? 5 : 0, avisos: i % 3, voltas: v,
    };
  });
  const porOrdem = (k) => carros.filter((c) => c.voltas.meta.length > k).sort((a, b) => a.voltas.meta[k] - b.voltas.meta[k]);
  for (let k = 0; k < voltas; k++) porOrdem(k).forEach((c, i) => (c.voltas.pos[k] = i + 1));
  const total = (c) => c.voltas.meta.at(-1) + c.pen_s * 1000 - c.voltas.meta.length * 1e7;
  [...carros].sort((a, b) => total(a) - total(b)).forEach((c, i) => (c.pos = i + 1));
  return { v: 1, final, carros };
}
