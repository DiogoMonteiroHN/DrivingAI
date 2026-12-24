// Voltas abertas para estudar (2.8): a telemetria de uma volta que o dono abriu, para quem
// tem sessão a comparar com a sua. O piloto não lê o ficheiro diretamente (o caminho tem o id
// da conta e da sessão): esta função, com a chave do servidor, confirma que a volta está
// aberta e devolve só a telemetria, já descomprimida e sem o número de flashbacks (que o
// produto nunca mostra). A lógica está aqui (testada sem Supabase); o resto em index.ts.
//
// Pedido: POST JSON {volta: uuid}, com o JWT do piloto → 200 application/octet-stream (o
// formato LMLAP descomprimido de agent/crates/lapfile; o site lê-o com lerVoltaDescomprimida).

export const MAX_FICHEIRO = 8 * 1024 * 1024; // o mesmo do site (web/src/lib/volta-ficheiro.ts)
/** Bytes do cabeçalho e de cada amostra (SAMPLE_BYTES em agent/crates/lapfile): distância e
 *  tempo de 4 bytes, velocidade de 2, acelerador, travão, volante e mudança de 1. */
const CABECALHO = 5 + 1 + 1 + 4 + 1 + 2 + 4 + 4;
const AMOSTRA = 4 + 4 + 2 + 1 + 1 + 1 + 1;
/** O maior ficheiro descomprimido válido: cabeçalho + 100 000 amostras. */
export const MAX_DESCOMPRIMIDO = CABECALHO + 100_000 * AMOSTRA;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const CAMINHO = /^laps\/[0-9a-f-]{36}\/[0-9a-f-]{36}\/[0-9]{1,3}\.zst$/;

export interface Deps {
  /** O piloto da sessão (null sem sessão válida). */
  piloto(): Promise<string | null>;
  /** Conta um pedido do piloto; false se passou o limite (120 por hora). */
  permitir(user: string): Promise<boolean>;
  /** O ficheiro de uma volta ABERTA (válida, com tempo), ou null. */
  ficheiroDaVoltaAberta(volta: string): Promise<string | null>;
  /** Os bytes do ficheiro (null se faltar ou passar de `max`). */
  descarregar(caminho: string, max: number): Promise<Uint8Array | null>;
  /** Descomprime (zstd), nunca mais do que `max` bytes; null se não der. */
  descomprimir(bytes: Uint8Array, max: number): Uint8Array | null;
}

/** O tamanho descomprimido que o cabeçalho zstd declara (a app escreve-o: zstd::bulk), ou
 *  null se não o declarar. Serve para nunca descomprimir mais do que o máximo. */
export function tamanhoDeclarado(z: Uint8Array): number | null {
  if (z.byteLength < 6) return null;
  const v = new DataView(z.buffer, z.byteOffset, z.byteLength);
  if (v.getUint32(0, true) !== 0xfd2fb528) return null;
  const fhd = z[4];
  const fcs = fhd >> 6;
  const unico = (fhd >> 5) & 1;
  const dict = [0, 1, 2, 4][fhd & 3];
  const tam = [unico ? 1 : 0, 2, 4, 8][fcs];
  if (tam === 0) return null;
  const o = 5 + (unico ? 0 : 1) + dict;
  if (z.byteLength < o + tam) return null;
  if (tam === 1) return z[o];
  if (tam === 2) return v.getUint16(o, true) + 256;
  if (tam === 4) return v.getUint32(o, true);
  const alto = v.getUint32(o + 4, true);
  return alto === 0 ? v.getUint32(o, true) : Number.MAX_SAFE_INTEGER;
}

/** O ficheiro descomprimido sem o número de flashbacks (bytes 12–13 a zero). null se não
 *  for um ficheiro de volta (LMLAP, versão 1, tamanho certo). */
export function semFlashbacks(raw: Uint8Array): Uint8Array | null {
  if (raw.byteLength < CABECALHO || raw.byteLength > MAX_DESCOMPRIMIDO) return null;
  if (String.fromCharCode(...raw.subarray(0, 5)) !== "LMLAP" || raw[5] !== 1) return null;
  const n = new DataView(raw.buffer, raw.byteOffset, raw.byteLength).getUint32(18, true);
  if (raw.byteLength !== CABECALHO + n * AMOSTRA) return null;
  const out = raw.slice();
  out[12] = 0;
  out[13] = 0;
  return out;
}

export type Resposta =
  | { status: 200; bytes: Uint8Array }
  | { status: number; body: Record<string, unknown> };

const erro = (status: number, e: string): Resposta => ({ status, body: { ok: false, erro: e } });

export async function handle(body: unknown, d: Deps): Promise<Resposta> {
  const volta = body && typeof body === "object" && !Array.isArray(body)
    ? (body as Record<string, unknown>).volta
    : null;
  if (typeof volta !== "string" || !UUID.test(volta.toLowerCase())) return erro(400, "volta");
  const user = await d.piloto();
  if (!user) return erro(401, "sessao");
  if (!(await d.permitir(user))) return erro(429, "limite");
  const caminho = await d.ficheiroDaVoltaAberta(volta.toLowerCase());
  // Fechada, inexistente ou de outro tipo: sempre a mesma resposta (não diz se existe).
  if (!caminho || !CAMINHO.test(caminho)) return erro(404, "fechada");
  const comprimido = await d.descarregar(caminho.slice("laps/".length), MAX_FICHEIRO);
  if (!comprimido) return erro(404, "sem_ficheiro");
  // Só se descomprime o que declara um tamanho válido (nada de "bombas" de descompressão).
  const declarado = tamanhoDeclarado(comprimido);
  if (declarado === null || declarado > MAX_DESCOMPRIMIDO) return erro(404, "sem_ficheiro");
  const raw = d.descomprimir(comprimido, declarado);
  const bytes = raw ? semFlashbacks(raw) : null;
  if (!bytes) return erro(404, "sem_ficheiro");
  return { status: 200, bytes };
}
