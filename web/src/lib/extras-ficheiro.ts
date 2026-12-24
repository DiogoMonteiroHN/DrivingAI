/** Extras de uma volta (`telemetria/<piloto>/<sessão>/<n>.zst`): motor, pneus, travões, bateria e o
 *  traçado de até 4 rivais, por distância. Formato `LMEXT` versão 1, byte a byte em
 *  `docs/formatos/EXTRAS-DA-VOLTA.md` (secção 1); quem o escreve é a app.
 *
 *  Ler é ler dados de fora: tamanho comprimido, declarado e descomprimido limitados, e o conteúdo
 *  tem de ter exatamente o tamanho que o cabeçalho diz. Um ficheiro estragado dá `null`, nunca
 *  rebenta. Um valor que falta ou fora dos limites é `null` (não se sabe), nunca 0. */
import * as zlib from "node:zlib";

/** O zstd do Node existe desde o 22.15 (os tipos instalados são do Node 20). Num Node sem
 *  ele, a telemetria completa fica indisponível (nunca rebenta). */
const zstdDecompressSync = (zlib as unknown as {
  zstdDecompressSync?: (b: Uint8Array, o: { maxOutputLength: number }) => Buffer;
}).zstdDecompressSync;

/** Um valor por ponto: o ponto `k` está a `k × passo` metros da meta. `null` = não se sabe. */
export type Coluna = (number | null)[];
/** Pela ordem do jogo: trás-esquerda, trás-direita, frente-esquerda, frente-direita. */
export type Rodas = [Coluna, Coluna, Coluna, Coluna];

/** Bytes de cada tipo e o valor reservado para "ausente". */
const TIPOS = {
  u8: { bytes: 1, ausente: 0xff },
  i8: { bytes: 1, ausente: -128 },
  u16: { bytes: 2, ausente: 0xffff },
  i16: { bytes: 2, ausente: -32768 },
  u32: { bytes: 4, ausente: 0xffffffff },
} as const;
/** `por`: quantas unidades do ficheiro fazem 1. `min` e `max` já convertidos. */
type Regra = { tipo: keyof typeof TIPOS; por: number; min: number; max: number };

/** O lugar na lista é o número do canal (o bit da máscara). */
const CANAIS = [
  { nome: "rpm", tipo: "u16", por: 1, min: 1, max: 25_000, passo: "rapido", colunas: 1 },
  { nome: "g_lat", tipo: "i16", por: 100, min: -50, max: 50, passo: "rapido", colunas: 1 },
  { nome: "g_long", tipo: "i16", por: 100, min: -50, max: 50, passo: "rapido", colunas: 1 },
  { nome: "ers_kj", tipo: "u16", por: 1, min: 0, max: 10_000, passo: "rapido", colunas: 1 },
  { nome: "ers_modo", tipo: "u8", por: 1, min: 0, max: 3, passo: "rapido", colunas: 1 },
  { nome: "ice_kw", tipo: "i16", por: 10, min: -2000, max: 2000, passo: "rapido", colunas: 1 },
  { nome: "mguk_kw", tipo: "i16", por: 10, min: -2000, max: 2000, passo: "rapido", colunas: 1 },
  { nome: "drs", tipo: "u8", por: 1, min: 0, max: 1, passo: "rapido", colunas: 1 },
  { nome: "aero", tipo: "u8", por: 1, min: 0, max: 1, passo: "rapido", colunas: 1 },
  { nome: "ultrapassagem", tipo: "u8", por: 1, min: 0, max: 1, passo: "rapido", colunas: 1 },
  { nome: "motor_c", tipo: "u8", por: 1, min: 1, max: 250, passo: "lento", colunas: 1 },
  { nome: "pneu_sup_c", tipo: "u8", por: 1, min: 1, max: 250, passo: "lento", colunas: 4 },
  { nome: "pneu_int_c", tipo: "u8", por: 1, min: 1, max: 200, passo: "lento", colunas: 4 },
  { nome: "travao_c", tipo: "u16", por: 1, min: 1, max: 2000, passo: "lento", colunas: 4 },
  { nome: "pressao_psi", tipo: "u16", por: 100, min: 1, max: 100, passo: "lento", colunas: 4 },
] as const;
type Canal = (typeof CANAIS)[number];
/** Só os canais que vieram no ficheiro (os outros não se sabem). */
export type CanaisExtras = { [C in Canal as C["nome"]]?: C["colunas"] extends 4 ? Rodas : Coluna };

const RIVAL = {
  t: { tipo: "u32", por: 1, min: 0, max: 3_600_000 },
  kmh: { tipo: "u16", por: 1, min: 0, max: 500 },
  acel: { tipo: "u8", por: 200, min: 0, max: 1 },
  trav: { tipo: "u8", por: 200, min: 0, max: 1 },
  mudanca: { tipo: "i8", por: 1, min: -1, max: 8 },
} as const satisfies Record<string, Regra>;

export type RivalExtras = {
  /** Índice do carro na sessão (0 a 23): o site escreve "Carro N" com N = índice + 1. */
  carro: number;
  /** A volta DELE: pode não ser a mesma do piloto. */
  volta: number;
  /** Quem era quando o piloto cruzou a meta. */
  daFrente: boolean;
  deTras: boolean;
  lider: boolean;
  maisRapida: boolean;
  anulada: boolean;
  boxes: boolean;
  tempoMs: number | null;
  /** Tempo desde o início da volta dele (ms), no passo rápido, como as outras colunas. */
  t: Coluna;
  kmh: Coluna;
  /** Acelerador e travão, de 0 a 1 (como em `Amostra`, de volta-ficheiro). */
  acel: Coluna;
  trav: Coluna;
  mudanca: Coluna;
};

export type ExtrasFicheiro = {
  volta: number;
  tempoMs: number | null;
  comprimentoM: number;
  passoRapidoM: number;
  passoLentoM: number;
  canais: CanaisExtras;
  rivais: RivalExtras[];
};

const MAGIC = "LMEXT";
const VERSAO = 1;
const BYTES_CABECALHO = 18;
const BYTES_CABECALHO_RIVAL = 8;
const MAX_PISTA_M = 30_000;
const MAX_PONTOS_RAPIDO = 6001;
const MAX_PONTOS_LENTO = 1501;
const MAX_RIVAIS = 4;
const MAX_TEMPO_MS = 3_600_000;
/** O limite do bucket `telemetria`. */
export const MAX_FICHEIRO_EXTRAS = 512 * 1024;

const bytesRival = (nr: number) =>
  BYTES_CABECALHO_RIVAL + nr * Object.values(RIVAL).reduce((s, r) => s + TIPOS[r.tipo].bytes, 0);
const bytesCanal = (c: Canal, nr: number, nl: number) => c.colunas * (c.passo === "rapido" ? nr : nl) * TIPOS[c.tipo].bytes;
/** O maior ficheiro descomprimido válido: a pista mais comprida, com tudo (349 627 bytes). */
export const MAX_EXTRAS_DESCOMPRIMIDO = BYTES_CABECALHO
  + CANAIS.reduce((s, c) => s + bytesCanal(c, MAX_PONTOS_RAPIDO, MAX_PONTOS_LENTO), 0)
  + MAX_RIVAIS * bytesRival(MAX_PONTOS_RAPIDO);

/** O tamanho descomprimido que o cabeçalho do zstd (RFC 8878, 3.1.1.1) declara. `null` se não for
 *  zstd ou não o declarar. */
function tamanhoDeclarado(f: Uint8Array): number | null {
  const v = new DataView(f.buffer, f.byteOffset, f.byteLength);
  if (f.byteLength < 5 || v.getUint32(0, true) !== 0xfd2fb528) return null;
  const descritor = f[4];
  const segmentoUnico = (descritor & 0x20) !== 0;
  // Janela (1 byte, só sem segmento único) e id do dicionário (0, 1, 2 ou 4 bytes) vêm antes.
  const o = 5 + (segmentoUnico ? 0 : 1) + [0, 1, 2, 4][descritor & 3];
  const bytes = [segmentoUnico ? 1 : 0, 2, 4, 8][descritor >> 6];
  if (bytes === 0 || f.byteLength < o + bytes) return null;
  if (bytes === 1) return f[o];
  if (bytes === 2) return v.getUint16(o, true) + 256;
  if (bytes === 4) return v.getUint32(o, true);
  return Number(v.getBigUint64(o, true));
}

/** Lê o ficheiro comprimido. `null` se não for um ficheiro de extras válido. */
export function lerExtras(ficheiro: Uint8Array): ExtrasFicheiro | null {
  if (ficheiro.byteLength > MAX_FICHEIRO_EXTRAS) return null;
  const declarado = tamanhoDeclarado(ficheiro);
  if (declarado === null || declarado > MAX_EXTRAS_DESCOMPRIMIDO) return null;
  if (!zstdDecompressSync) {
    console.warn("extras-ficheiro: este Node não tem zstd (precisa do 22.15 ou mais recente)");
    return null;
  }
  let raw: Buffer;
  try {
    // Nunca descomprimir mais do que o maior ficheiro válido possível.
    raw = zstdDecompressSync(ficheiro, { maxOutputLength: MAX_EXTRAS_DESCOMPRIMIDO });
  } catch {
    return null;
  }
  return raw.byteLength === declarado ? lerExtrasDescomprimidos(raw) : null;
}

/** Lê o formato já descomprimido (separado para os testes). */
export function lerExtrasDescomprimidos(raw: Uint8Array): ExtrasFicheiro | null {
  if (raw.byteLength < BYTES_CABECALHO) return null;
  const v = new DataView(raw.buffer, raw.byteOffset, raw.byteLength);
  for (let i = 0; i < 5; i++) if (raw[i] !== MAGIC.charCodeAt(i)) return null;
  if (raw[5] !== VERSAO) return null;
  const comprimentoM = v.getUint16(11, true);
  const passoRapidoM = raw[13];
  const passoLentoM = raw[14];
  const mascara = v.getUint16(15, true);
  const nRivais = raw[17];
  const passoOk = (p: number) => p >= 1 && p <= 100;
  if (comprimentoM < 1 || comprimentoM > MAX_PISTA_M || !passoOk(passoRapidoM) || !passoOk(passoLentoM)) return null;
  const nr = Math.floor(comprimentoM / passoRapidoM) + 1;
  const nl = Math.floor(comprimentoM / passoLentoM) + 1;
  if (nr > MAX_PONTOS_RAPIDO || nl > MAX_PONTOS_LENTO) return null;
  if (mascara >> CANAIS.length !== 0 || nRivais > MAX_RIVAIS || (mascara === 0 && nRivais === 0)) return null;
  // Formato canónico: exatamente o cabeçalho, os canais e os rivais, nada a mais nem a menos.
  const presentes = CANAIS.filter((_, i) => mascara & (1 << i));
  const tamanho = BYTES_CABECALHO + presentes.reduce((s, c) => s + bytesCanal(c, nr, nl), 0) + nRivais * bytesRival(nr);
  if (raw.byteLength !== tamanho) return null;

  let o = BYTES_CABECALHO;
  const coluna = (r: Regra, n: number): Coluna => {
    const { bytes, ausente } = TIPOS[r.tipo];
    const c: Coluna = new Array(n);
    // As colunas de 2 e 4 bytes vêm em diferenças, a dar a volta no tamanho do tipo.
    let acc = 0;
    for (let i = 0; i < n; i++, o += bytes) {
      let x: number;
      if (bytes === 1) {
        x = r.tipo === "i8" ? v.getInt8(o) : raw[o];
      } else if (bytes === 2) {
        acc = (acc + v.getUint16(o, true)) & 0xffff;
        x = r.tipo === "i16" ? (acc << 16) >> 16 : acc;
      } else {
        acc = (acc + v.getUint32(o, true)) >>> 0;
        x = acc;
      }
      const valor = x / r.por;
      c[i] = x === ausente || valor < r.min || valor > r.max ? null : valor;
    }
    return c;
  };

  const canais: Record<string, Coluna | Coluna[]> = {};
  for (const c of presentes) {
    const n = c.passo === "rapido" ? nr : nl;
    canais[c.nome] = c.colunas === 4 ? Array.from({ length: 4 }, () => coluna(c, n)) : coluna(c, n);
  }

  const rivais: RivalExtras[] = [];
  let anterior = -1;
  for (let i = 0; i < nRivais; i++) {
    const [carro, volta, papeis, estado] = raw.subarray(o, o + 4);
    // Por ordem de (carro, volta), sem repetir.
    const ordem = carro * 256 + volta;
    if (carro > 23 || papeis < 1 || papeis > 15 || estado > 3 || ordem <= anterior) return null;
    anterior = ordem;
    const tempoMs = tempo(v.getUint32(o + 4, true));
    o += BYTES_CABECALHO_RIVAL;
    rivais.push({
      carro, volta,
      daFrente: (papeis & 1) !== 0, deTras: (papeis & 2) !== 0, lider: (papeis & 4) !== 0, maisRapida: (papeis & 8) !== 0,
      anulada: (estado & 1) !== 0, boxes: (estado & 2) !== 0,
      tempoMs,
      // Pela ordem do ficheiro: cada `coluna` avança `o`.
      t: coluna(RIVAL.t, nr), kmh: coluna(RIVAL.kmh, nr), acel: coluna(RIVAL.acel, nr), trav: coluna(RIVAL.trav, nr),
      mudanca: coluna(RIVAL.mudanca, nr),
    });
  }
  return { volta: raw[6], tempoMs: tempo(v.getUint32(7, true)), comprimentoM, passoRapidoM, passoLentoM, canais: canais as CanaisExtras, rivais };
}

/** 0 é "não se sabe"; acima de uma hora também. */
const tempo = (ms: number) => (ms === 0 || ms > MAX_TEMPO_MS ? null : ms);

/** O ficheiro é mesmo desta volta? Um que ficou de uma volta desfeita (flashback) tem outro tempo e
 *  nunca se mostra na que a substituiu. */
export function saoDaVolta(e: ExtrasFicheiro, volta: { numero: number; tempo_ms: number | null }): boolean {
  return e.volta === volta.numero && e.tempoMs === volta.tempo_ms;
}
