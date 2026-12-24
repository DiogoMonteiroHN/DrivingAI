/** Ficheiro de uma volta (`laps/<piloto>/<sessão>/<n>.zst`), o mesmo formato que a app
 *  escreve (`agent/crates/lapfile`): cabeçalho `LMLAP`, amostras em colunas, zstd.
 *
 *  Ler é ler dados de fora: tamanho comprimido e descomprimido limitados, número de amostras
 *  limitado, e as amostras passam pela mesma limpeza da app (distância dentro da pista, a
 *  crescer, tempo sem andar para trás). Um ficheiro estragado dá `null`, nunca rebenta. */
import * as zlib from "node:zlib";

/** O zstd do Node existe desde o 22.15 (os tipos instalados são do Node 20). Num Node sem
 *  ele, a telemetria fica indisponível (nunca rebenta). */
const zstdDecompressSync = (zlib as unknown as {
  zstdDecompressSync?: (b: Uint8Array, o: { maxOutputLength: number }) => Buffer;
}).zstdDecompressSync;

export type Amostra = {
  /** Metros desde a linha de meta. */
  d: number;
  /** Tempo desde o início da volta (ms). */
  t: number;
  kmh: number;
  /** Acelerador e travão, de 0 a 1. */
  acel: number;
  trav: number;
  /** Volante, de −1 a 1. */
  vol: number;
  mudanca: number;
};

export type VoltaFicheiro = {
  numero: number;
  tempoMs: number;
  valida: boolean;
  boxes: boolean;
  flashbacks: number;
  comprimentoM: number;
  amostras: Amostra[];
};

const MAGIC = "LMLAP";
const VERSAO = 1;
/** Iguais aos da app: uma volta de 10 min a 120 Hz tem 72 000 amostras. */
export const MAX_AMOSTRAS = 100_000;
const BYTES_AMOSTRA = 4 + 4 + 2 + 1 + 1 + 1 + 1;
const BYTES_CABECALHO = 5 + 1 + 1 + 4 + 1 + 2 + 4 + 4;
/** O maior ficheiro descomprimido válido (o mesmo da função `volta-aberta`). */
export const MAX_DESCOMPRIMIDO = BYTES_CABECALHO + MAX_AMOSTRAS * BYTES_AMOSTRA;
export const MAX_FICHEIRO = 8 * 1024 * 1024;
const MAX_PISTA_M = 30_000;

/** Lê o ficheiro comprimido. `null` se não for um ficheiro de volta válido. */
export function lerVolta(ficheiro: Uint8Array): VoltaFicheiro | null {
  if (ficheiro.byteLength === 0 || ficheiro.byteLength > MAX_FICHEIRO) return null;
  if (!zstdDecompressSync) {
    console.warn("volta-ficheiro: este Node não tem zstd (precisa do 22.15 ou mais recente)");
    return null;
  }
  let raw: Buffer;
  try {
    // Nunca descomprimir mais do que o maior ficheiro válido possível.
    raw = zstdDecompressSync(ficheiro, { maxOutputLength: MAX_DESCOMPRIMIDO });
  } catch {
    return null;
  }
  return lerVoltaDescomprimida(raw);
}

/** Lê o formato já descomprimido (separado para os testes). */
export function lerVoltaDescomprimida(raw: Uint8Array): VoltaFicheiro | null {
  if (raw.byteLength < BYTES_CABECALHO) return null;
  const v = new DataView(raw.buffer, raw.byteOffset, raw.byteLength);
  for (let i = 0; i < 5; i++) if (raw[i] !== MAGIC.charCodeAt(i)) return null;
  if (raw[5] !== VERSAO) return null;
  const numero = raw[6];
  const tempoMs = v.getUint32(7, true);
  const flags = raw[11];
  const flashbacks = v.getUint16(12, true);
  const comprimentoM = v.getFloat32(14, true);
  if (!(Number.isFinite(comprimentoM) && comprimentoM > 0 && comprimentoM <= MAX_PISTA_M)) return null;
  const n = v.getUint32(18, true);
  if (n > MAX_AMOSTRAS) return null;
  // Formato canónico: exatamente o cabeçalho e as colunas, nada a mais nem a menos.
  if (raw.byteLength !== BYTES_CABECALHO + n * BYTES_AMOSTRA) return null;
  let o = BYTES_CABECALHO;
  const dist = new Float32Array(n);
  for (let i = 0; i < n; i++, o += 4) dist[i] = v.getFloat32(o, true);
  const tempo = new Uint32Array(n);
  let acc = 0;
  for (let i = 0; i < n; i++, o += 4) {
    acc = (acc + v.getUint32(o, true)) >>> 0;
    tempo[i] = acc;
  }
  const vel = new Float32Array(n);
  for (let i = 0; i < n; i++, o += 2) vel[i] = v.getUint16(o, true) / 100;
  const acel = o; o += n;
  const trav = o; o += n;
  const vol = o; o += n;
  const mud = o;
  const amostras: Amostra[] = [];
  for (let i = 0; i < n; i++) {
    const d = dist[i];
    // A mesma limpeza da app (Lap::new): dentro da pista e sempre a andar para a frente.
    if (!Number.isFinite(d) || d < 0 || d > comprimentoM) continue;
    const ult = amostras[amostras.length - 1];
    if (ult && !(d > ult.d && tempo[i] >= ult.t)) continue;
    amostras.push({
      d,
      t: tempo[i],
      kmh: vel[i],
      acel: raw[acel + i] / 255,
      trav: raw[trav + i] / 255,
      // -128 não é escrito pela app, mas um ficheiro hostil pode trazê-lo.
      vol: Math.max(-1, v.getInt8(vol + i) / 127),
      mudanca: v.getInt8(mud + i),
    });
  }
  return {
    numero,
    tempoMs,
    valida: (flags & 1) !== 0,
    boxes: (flags & 2) !== 0,
    flashbacks,
    comprimentoM,
    amostras,
  };
}

/** Tempo (ms) na distância `d`, interpolado entre amostras. `null` fora das amostras. */
export function tempoEm(s: Amostra[], d: number): number | null {
  if (s.length === 0 || !Number.isFinite(d) || d < s[0].d || d > s[s.length - 1].d) return null;
  const i = primeiroIndice(s, (x) => x.d >= d);
  const depois = s[Math.min(i, s.length - 1)];
  const antes = i === 0 ? depois : s[i - 1];
  const vao = depois.d - antes.d;
  if (vao <= 0) return depois.t;
  return antes.t + ((d - antes.d) / vao) * (depois.t - antes.t);
}

/** Velocidade (km/h) na distância `d`, interpolada. `null` fora das amostras. */
export function velocidadeEm(s: Amostra[], d: number): number | null {
  if (s.length === 0 || !Number.isFinite(d) || d < s[0].d || d > s[s.length - 1].d) return null;
  const i = primeiroIndice(s, (x) => x.d >= d);
  const depois = s[Math.min(i, s.length - 1)];
  const antes = i === 0 ? depois : s[i - 1];
  const vao = depois.d - antes.d;
  if (vao <= 0) return depois.kmh;
  return antes.kmh + ((d - antes.d) / vao) * (depois.kmh - antes.kmh);
}

/** Primeiro índice em que `cond` é verdade (as amostras estão ordenadas pela distância). */
export function primeiroIndice(s: Amostra[], cond: (a: Amostra) => boolean): number {
  let lo = 0;
  let hi = s.length;
  while (lo < hi) {
    const m = (lo + hi) >> 1;
    if (cond(s[m])) hi = m;
    else lo = m + 1;
  }
  return lo;
}
