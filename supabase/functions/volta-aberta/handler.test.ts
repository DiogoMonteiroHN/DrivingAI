// node --experimental-strip-types --test supabase/functions/volta-aberta/handler.test.ts
// (Quais voltas estão abertas é da base de dados: ver supabase/tests/425_voltas_abertas.sql.)
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as zlib from "node:zlib";
import { lerVoltaDescomprimida } from "../../../web/src/lib/volta-ficheiro.ts";
import { type Deps, handle, MAX_DESCOMPRIMIDO, MAX_FICHEIRO, semFlashbacks, tamanhoDeclarado } from "./handler.ts";

/** Uma volta escrita pela app: o teste de agent/crates/lapfile confirma que é o que ela escreve. */
const DA_APP = new Uint8Array(readFileSync(new URL("../../../agent/crates/lapfile/exemplo.zst", import.meta.url)));
const unzstd = (b: Uint8Array) => new Uint8Array((zlib as unknown as { zstdDecompressSync(b: Uint8Array): Buffer }).zstdDecompressSync(b));
const zstd = (b: Uint8Array) => new Uint8Array((zlib as unknown as { zstdCompressSync(b: Uint8Array): Buffer }).zstdCompressSync(b));

const U = "0b7c6a1e-1d2f-4c3b-9a8e-112233445566";
const V = "a1b2c3d4-0000-4000-8000-abcdefabcdef";
const CAM = `laps/${U}/${V}/3.zst`;

/** Um ficheiro LMLAP descomprimido com `n` amostras e 3 flashbacks. */
function lmlap(n = 2): Uint8Array {
  const b = new Uint8Array(22 + n * 14);
  b.set([..."LMLAP"].map((c) => c.charCodeAt(0)), 0);
  b[5] = 1;
  b[6] = 7;
  const v = new DataView(b.buffer);
  v.setUint16(12, 3, true);
  v.setFloat32(14, 5000, true);
  v.setUint32(18, n, true);
  return b;
}

function deps(o: { piloto?: string | null; permitir?: boolean; caminho?: string | null; bytes?: Uint8Array | null; raw?: Uint8Array | null } = {}) {
  const pedidos: string[] = [];
  const d: Deps = {
    piloto: async () => (o.piloto === undefined ? U : o.piloto),
    permitir: async (u) => {
      pedidos.push(`conta:${u}`);
      return o.permitir ?? true;
    },
    ficheiroDaVoltaAberta: async (v) => {
      pedidos.push(`volta:${v}`);
      return o.caminho === undefined ? CAM : o.caminho;
    },
    descarregar: async (c, max) => {
      pedidos.push(`ficheiro:${c}:${max}`);
      return o.bytes === undefined ? zstd(lmlap()) : o.bytes;
    },
    descomprimir: (_b, _max) => (o.raw === undefined ? lmlap() : o.raw),
  };
  return { d, pedidos };
}

test("devolve a telemetria de uma volta aberta, sem o caminho nem os flashbacks", async () => {
  const { d, pedidos } = deps();
  const r = await handle({ volta: V.toUpperCase() }, d);
  assert.equal(r.status, 200);
  assert.ok("bytes" in r && r.bytes.length === 22 + 2 * 14);
  if ("bytes" in r) {
    assert.equal(new DataView(r.bytes.buffer, r.bytes.byteOffset).getUint16(12, true), 0, "sem flashbacks");
    assert.equal(r.bytes[6], 7, "o resto fica igual");
    // O site lê o que a função devolve: os dois têm de contar os mesmos bytes por amostra.
    assert.equal(lerVoltaDescomprimida(r.bytes)?.numero, 7);
  }
  assert.deepEqual(pedidos, [`conta:${U}`, `volta:${V}`, `ficheiro:${U}/${V}/3.zst:${MAX_FICHEIRO}`]);
  assert.ok(!("body" in r));
});

test("lê um ficheiro escrito pela app, e só lhe tira o número de flashbacks", async () => {
  const { d } = deps({ bytes: DA_APP });
  const r = await handle({ volta: V }, { ...d, descomprimir: unzstd });
  assert.ok(r.status === 200 && "bytes" in r, JSON.stringify(r));
  const esperado = unzstd(DA_APP);
  assert.equal(new DataView(esperado.buffer, esperado.byteOffset).getUint16(12, true), 2, "o exemplo tem flashbacks");
  esperado[12] = 0;
  assert.deepEqual(r.bytes, esperado);
});

test("recusa sem sessão, pedido estranho, volta fechada ou caminho estranho", async () => {
  assert.equal((await handle({ volta: V }, deps({ piloto: null }).d)).status, 401);
  for (const b of [null, [], { volta: "x" }, { volta: 5 }, "volta"]) {
    assert.equal((await handle(b, deps().d)).status, 400, JSON.stringify(b));
  }
  assert.equal((await handle({ volta: V }, deps({ caminho: null }).d)).status, 404);
  assert.equal((await handle({ volta: V }, deps({ caminho: "clips/../x" }).d)).status, 404);
  assert.equal((await handle({ volta: V }, deps({ bytes: null }).d)).status, 404);
  assert.equal((await handle({ volta: V }, deps({ bytes: new Uint8Array([1, 2, 3]) }).d)).status, 404, "não é zstd");
  assert.equal((await handle({ volta: V }, deps({ bytes: zstd(new Uint8Array(MAX_DESCOMPRIMIDO + 1)) }).d)).status, 404, "grande demais");
  assert.equal((await handle({ volta: V }, deps({ raw: null }).d)).status, 404, "não descomprime");
  assert.equal((await handle({ volta: V }, deps({ raw: new Uint8Array(40) }).d)).status, 404, "não é LMLAP");
});

test("tamanho declarado no cabeçalho zstd", () => {
  for (const n of [10, 300, 70_000, 1_400_022]) assert.equal(tamanhoDeclarado(zstd(new Uint8Array(n))), n, String(n));
  assert.equal(tamanhoDeclarado(new Uint8Array([0x28, 0xb5, 0x2f, 0xfd])), null, "curto");
});

test("semFlashbacks só aceita o formato certo", () => {
  assert.equal(semFlashbacks(lmlap(3).subarray(0, 50)), null, "tamanho errado");
  const x = lmlap();
  x[5] = 2;
  assert.equal(semFlashbacks(x), null, "versão desconhecida");
  const y = lmlap();
  semFlashbacks(y);
  assert.equal(new DataView(y.buffer).getUint16(12, true), 3, "não mexe no original");
});

test("acima do limite responde 429 sem ler a volta", async () => {
  const { d, pedidos } = deps({ permitir: false });
  assert.equal((await handle({ volta: V }, d)).status, 429);
  assert.deepEqual(pedidos, [`conta:${U}`]);
});

test("sem sessão não pergunta nada à base de dados", async () => {
  const { d, pedidos } = deps({ piloto: null });
  await handle({ volta: V }, d);
  assert.deepEqual(pedidos, []);
});
