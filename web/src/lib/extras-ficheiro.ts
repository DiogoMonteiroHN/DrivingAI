/** Extras de uma volta (`telemetria/<piloto>/<sessão>/<n>.zst`): motor, pneus, travões, bateria e o
 *  traçado de até 4 rivais, por distância, comprimidos com zstd. Só no servidor (o browser não tem
 *  zstd); o conteúdo lê-o `extras-formato.ts`.
 *
 *  Ler é ler dados de fora: tamanho comprimido, declarado e descomprimido limitados. Um ficheiro
 *  estragado dá `null`, nunca rebenta. */
import * as zlib from "node:zlib";
import { lerExtrasDescomprimidos, MAX_EXTRAS_DESCOMPRIMIDO, type ExtrasFicheiro } from "./extras-formato.ts";

/** O zstd do Node existe desde o 22.15 (os tipos instalados são do Node 20). Num Node sem
 *  ele, a telemetria completa fica indisponível (nunca rebenta). */
const zstdDecompressSync = (zlib as unknown as {
  zstdDecompressSync?: (b: Uint8Array, o: { maxOutputLength: number }) => Buffer;
}).zstdDecompressSync;

/** O limite do bucket `telemetria`. */
export const MAX_FICHEIRO_EXTRAS = 512 * 1024;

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

/** O conteúdo do ficheiro, sem o conferir por dentro. `null` se passar dos limites ou não for zstd. */
export function descomprimirExtras(ficheiro: Uint8Array): Uint8Array | null {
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
  return raw.byteLength === declarado ? raw : null;
}

/** Lê o ficheiro comprimido. `null` se não for um ficheiro de extras válido. */
export function lerExtras(ficheiro: Uint8Array): ExtrasFicheiro | null {
  const raw = descomprimirExtras(ficheiro);
  return raw && lerExtrasDescomprimidos(raw);
}
