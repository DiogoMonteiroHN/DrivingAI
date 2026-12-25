import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import * as zlib from "node:zlib";
import { lerExtras, MAX_FICHEIRO_EXTRAS } from "./extras-ficheiro.ts";
import { lerExtrasDescomprimidos, MAX_EXTRAS_DESCOMPRIMIDO, saoDaVolta, semRivais } from "./extras-formato.ts";

const { zstdCompressSync } = zlib as unknown as { zstdCompressSync: (b: Uint8Array) => Buffer };

// O exemplo de docs/formatos/EXTRAS-DA-VOLTA.md (secção 1), que a app também usa. Não são dados reais.
const EXEMPLO = Buffer.from(
  "4c4d45585401030046010014000514835401f82afa000dd4192eceff000083ff" +
  "8dfff080368100000101ff696a5f605e5f5aff5b5c66080200640803000109fe" +
  "f6060902000603090044440100000000003e0000003f00000082fffffffb0000" +
  "00200101000100ddfe2401c8c8b4ff00000000ff280808088007", "hex");
const EXEMPLO_ZSTD = Buffer.from(
  "28b52ffd207ad103004c4d45585401030046010014000514835401f82afa000d" +
  "d4192eceff000083ff8dfff080368100000101ff696a5f605e5f5aff5b5c6608" +
  "0200640803000109fef6060902000603090044440100000000003e0000003f00" +
  "000082fffffffb000000200101000100ddfe2401c8c8b4ff00000000ff280808" +
  "088007", "hex");
const ESPERADO = {
  volta: 3,
  tempoMs: 83456,
  comprimentoM: 20,
  passoRapidoM: 5,
  passoLentoM: 20,
  canais: {
    rpm: [11000, 11250, null, 11800, 11750],
    g_lat: [0, -1.25, -2.4, null, 3.1],
    drs: [0, 0, 1, 1, null],
    motor_c: [105, 106],
    pneu_int_c: [[95, 96], [94, 95], [90, null], [91, 92]],
    pressao_psi: [[21.5, 21.52], [21.48, 21.51], [23.05, null], [23.1, 23.12]],
  },
  rivais: [{
    carro: 6, volta: 3, daFrente: true, deTras: false, lider: false, maisRapida: true, anulada: false, boxes: false, tempoMs: 83012,
    t: [0, 62, 125, null, 250],
    kmh: [288, 289, 290, null, 291],
    acel: [1, 1, 0.9, null, 0],
    trav: [0, 0, 0, null, 0.2],
    mudanca: [8, 8, 8, null, 7],
  }],
};
const com = (mudancas: Record<number, number>) => {
  const b = Buffer.from(EXEMPLO);
  for (const [i, x] of Object.entries(mudancas)) b[Number(i)] = x;
  return b;
};
/** Só o cabeçalho, a pedir o que se quiser. */
const cabecalho = (comprimento: number, rapido: number, lento: number, mascara: number, rivais: number, bytes = 0) => {
  const b = Buffer.alloc(18 + bytes);
  b.write("LMEXT", "latin1");
  b[5] = 1;
  b[6] = 7;
  b.writeUInt16LE(comprimento, 11);
  b[13] = rapido;
  b[14] = lento;
  b.writeUInt16LE(mascara, 15);
  b[17] = rivais;
  return b;
};

test("o exemplo do contrato, comprimido e não", () => {
  assert.equal(EXEMPLO.length, 122);
  assert.equal(EXEMPLO_ZSTD.length, 131);
  assert.deepEqual(lerExtrasDescomprimidos(EXEMPLO), ESPERADO);
  assert.deepEqual(lerExtras(EXEMPLO_ZSTD), ESPERADO);
  // Uma vista a meio de um buffer (como vem da rede) lê-se igual.
  assert.deepEqual(lerExtras(Buffer.concat([Buffer.from([1, 2, 3]), EXEMPLO_ZSTD]).subarray(3)), ESPERADO);
});

test("um ficheiro escrito pela app lê-se com os valores que ela lá pôs", () => {
  // Uma volta sintética (ver o LEIA-ME de lá): o `.zst` é o que a app envia, o `.json` diz o que lá
  // está, nas unidades do ficheiro e com `null` onde não se sabe.
  const dados = (nome: string) => readFileSync(new URL(`../../../agent/crates/extras/tests/dados/${nome}`, import.meta.url));
  type Bruta = (number | null)[];
  const e = JSON.parse(dados("extras-sintetico.json").toString("utf8")) as {
    volta: number; tempo_ms: number | null; comprimento_m: number; passo_rapido_m: number; passo_lento_m: number;
    canais: Record<string, Bruta | Bruta[]>;
    rivais: { carro: number; volta: number; papeis: number; estado: number; tempo_ms: number | null; t: Bruta; v: Bruta; a: Bruta; b: Bruta; m: Bruta }[];
  };
  const lido = lerExtras(dados("extras-sintetico.zst"));
  assert.ok(lido);
  assert.deepEqual([lido.volta, lido.tempoMs, lido.comprimentoM, lido.passoRapidoM, lido.passoLentoM],
    [e.volta, e.tempo_ms, e.comprimento_m, e.passo_rapido_m, e.passo_lento_m]);

  // Quantas unidades do ficheiro fazem 1 (secção 1 do contrato); os outros canais vão tal e qual.
  const porUm: Record<string, number> = { g_lat: 100, g_long: 100, ice_kw: 10, mguk_kw: 10, pressao_psi: 100 };
  const dividir = (c: Bruta, por: number) => c.map((x) => (x === null ? null : x / por));
  const canais = Object.fromEntries(Object.entries(e.canais).map(([nome, c]) => {
    const por = porUm[nome] ?? 1;
    return [nome, Array.isArray(c[0]) ? (c as Bruta[]).map((r) => dividir(r, por)) : dividir(c as Bruta, por)];
  }));
  assert.deepEqual(lido.canais, canais);
  assert.ok(Object.keys(canais).length >= 14 && lido.canais.rpm?.includes(null), "tem todos os canais e um buraco");

  assert.deepEqual(lido.rivais, e.rivais.map((r) => ({
    carro: r.carro, volta: r.volta, tempoMs: r.tempo_ms,
    daFrente: (r.papeis & 1) !== 0, deTras: (r.papeis & 2) !== 0, lider: (r.papeis & 4) !== 0, maisRapida: (r.papeis & 8) !== 0,
    anulada: (r.estado & 1) !== 0, boxes: (r.estado & 2) !== 0,
    t: r.t, kmh: r.v, acel: dividir(r.a, 200), trav: dividir(r.b, 200), mudanca: r.m,
  })));
  assert.ok(lido.rivais.length >= 3);
  assert.equal(saoDaVolta(lido, { numero: e.volta, tempo_ms: e.tempo_ms }), true);
});

test("recusa cortes, bytes a mais e o que sai do formato", () => {
  for (let n = 0; n < EXEMPLO.length; n++) assert.equal(lerExtrasDescomprimidos(EXEMPLO.subarray(0, n)), null, `corte em ${n}`);
  assert.equal(lerExtrasDescomprimidos(Buffer.concat([EXEMPLO, Buffer.from([0])])), null, "1 byte a mais");
  const recusadas: Record<string, Record<number, number>> = {
    marca: { 0: 0x6c }, versão: { 5: 2 }, "pista de 0 m": { 11: 0, 12: 0 }, "passo 0": { 13: 0 }, "passo lento 0": { 14: 0 }, "passo 101": { 14: 101 },
    "bit 15": { 16: 0xd4 }, "5 rivais": { 17: 5 }, "0 rivais (com bytes a mais)": { 17: 0 },
    "carro 24": { 69: 24 }, "sem papel": { 71: 0 }, "papéis 16": { 71: 16 }, "estado 4": { 72: 4 },
  };
  for (const [nome, m] of Object.entries(recusadas)) assert.equal(lerExtrasDescomprimidos(com(m)), null, nome);
});

test("limites do cabeçalho", () => {
  // Só `rpm` (2 bytes por ponto do passo rápido).
  const rpm = (comprimento: number, rapido: number) => lerExtrasDescomprimidos(cabecalho(comprimento, rapido, 100, 1, 0, 2 * (Math.floor(comprimento / rapido) + 1)));
  assert.equal(rpm(30_000, 5)?.canais.rpm?.length, 6001);
  assert.equal(rpm(30_001, 6), null, "pista acima de 30 km");
  assert.equal(rpm(30_000, 4), null, "pontos a mais no passo rápido");
  assert.equal(rpm(1, 100)?.canais.rpm?.length, 1);
  assert.equal(lerExtrasDescomprimidos(cabecalho(30_000, 5, 20, 1 << 10, 0, 1501))?.canais.motor_c?.length, 1501);
  assert.equal(lerExtrasDescomprimidos(cabecalho(30_000, 5, 19, 1 << 10, 0, 1579)), null, "pontos a mais no passo lento");
  assert.equal(lerExtrasDescomprimidos(cabecalho(20, 5, 20, 0, 0)), null, "sem canais nem rivais");
  const so = rpm(20, 5);
  assert.deepEqual([so?.volta, so?.tempoMs, so?.rivais], [7, null, []]);
  assert.deepEqual(so?.canais, { rpm: [null, null, null, null, null] }, "rpm a 0 é ausente");
});

test("um valor fora dos limites fica ausente; o resto do ficheiro serve", () => {
  assert.deepEqual(lerExtrasDescomprimidos(com({ 43: 0xfb }))?.canais.motor_c, [null, 106], "251 °C");
  assert.deepEqual(lerExtrasDescomprimidos(com({ 43: 0 }))?.canais.motor_c, [null, 106], "0 °C");
  assert.deepEqual(lerExtrasDescomprimidos(com({ 38: 2 }))?.canais.drs, [null, 0, 1, 1, null], "drs 2");
  assert.deepEqual(lerExtrasDescomprimidos(com({ 45: 201 }))?.canais.pneu_int_c?.[0], [null, 96], "201 °C no interior");
  assert.deepEqual(lerExtrasDescomprimidos(com({ 107: 201, 117: 9, 118: 0xff, 119: 0xfe }))?.rivais[0].acel, [null, 1, 0.9, null, 0], "acima de 100 %");
  assert.deepEqual(lerExtrasDescomprimidos(com({ 117: 9, 118: 0xff, 119: 0xfe }))?.rivais[0].mudanca, [null, -1, null, null, 7], "marcha-atrás sim, 9 e −2 não");
  // −50,01 g e 50 g (a primeira diferença é o próprio valor).
  const g = cabecalho(5, 5, 100, 1 << 1, 0, 4);
  g.writeInt16LE(-5001, 18);
  g.writeUInt16LE((5000 + 5001) & 0xffff, 20);
  assert.deepEqual(lerExtrasDescomprimidos(g)?.canais.g_lat, [null, 50]);
  // Tempos: acima de uma hora não se sabe.
  const t = Buffer.from(EXEMPLO);
  t.writeUInt32LE(3_600_001, 7);
  t.writeUInt32LE(3_600_000, 73);
  const lido = lerExtrasDescomprimidos(t);
  assert.deepEqual([lido?.tempoMs, lido?.rivais[0].tempoMs], [null, 3_600_000]);
});

test("rivais por ordem de carro e volta, sem repetir", () => {
  const bloco = (carro: number, volta: number) => Buffer.concat([Buffer.from([carro, volta, 15, 3, 0, 0, 0, 0]), Buffer.alloc(9 * 5, 0xff)]);
  const dois = (a: Buffer, b: Buffer) => lerExtrasDescomprimidos(Buffer.concat([cabecalho(20, 5, 20, 0, 2), a, b]));
  assert.equal(dois(bloco(6, 3), bloco(6, 3)), null, "repetido");
  assert.equal(dois(bloco(6, 4), bloco(6, 3)), null, "volta para trás");
  assert.equal(dois(bloco(7, 1), bloco(6, 9)), null, "carro para trás");
  const ok = dois(bloco(6, 3), bloco(6, 4));
  assert.deepEqual(ok?.rivais.map((r) => [r.carro, r.volta, r.daFrente && r.deTras && r.lider && r.maisRapida, r.anulada && r.boxes, r.tempoMs]),
    [[6, 3, true, true, null], [6, 4, true, true, null]]);
  // Tudo a 0xff em diferenças não é "ausente": 65535, 65534, … saem dos limites e ficam ausentes na mesma.
  assert.ok(ok?.rivais.every((r) => [r.t, r.kmh, r.acel, r.trav].flat().every((x) => x === null)));
});

test("o maior ficheiro possível", () => {
  assert.equal(MAX_EXTRAS_DESCOMPRIMIDO, 349_627, "o do contrato");
  const b = cabecalho(30_000, 5, 20, 0x7fff, 4, MAX_EXTRAS_DESCOMPRIMIDO - 18);
  for (let i = 0; i < 4; i++) {
    const o = MAX_EXTRAS_DESCOMPRIMIDO - (4 - i) * (8 + 9 * 6001);
    b[o] = i;
    b[o + 2] = 1;
  }
  const e = lerExtras(zstdCompressSync(b));
  assert.equal(Object.keys(e?.canais ?? {}).length, 15);
  assert.deepEqual([e?.canais.g_long?.length, e?.canais.travao_c?.length, e?.canais.travao_c?.[3].length, e?.rivais.length], [6001, 4, 1501, 4]);
});

test("ficheiro comprimido: tamanho, zstd e tamanho declarado", async () => {
  assert.equal(lerExtras(new Uint8Array(0)), null);
  assert.equal(lerExtras(EXEMPLO), null, "sem comprimir");
  assert.equal(lerExtras(zlib.gzipSync(EXEMPLO)), null, "gzip");
  for (let n = 0; n < EXEMPLO_ZSTD.length; n++) assert.equal(lerExtras(EXEMPLO_ZSTD.subarray(0, n)), null, `corte em ${n}`);
  assert.deepEqual(lerExtras(Buffer.concat([EXEMPLO_ZSTD, Buffer.from("lixo")])), ESPERADO, "o que vem depois do zstd não se lê");
  // Acima do limite do bucket recusa-se sem descomprimir (o zstd lia-o na mesma).
  const cheio = Buffer.concat([EXEMPLO_ZSTD, Buffer.alloc(MAX_FICHEIRO_EXTRAS + 1 - EXEMPLO_ZSTD.length)]);
  assert.equal(lerExtras(cheio), null);
  // Uma bomba: declara mais do que o maior ficheiro válido, ou mente no tamanho que declara.
  assert.equal(lerExtras(zstdCompressSync(Buffer.alloc(50_000_000))), null);
  const mente = Buffer.from(EXEMPLO_ZSTD);
  mente[5] = 0x79;
  assert.equal(lerExtras(mente), null, "declara 121 e tem 122");
  // Sem tamanho declarado (compressão aos bocados): recusa-se, mesmo com o conteúdo certo.
  const { createZstdCompress, zstdDecompressSync } = zlib as unknown as {
    createZstdCompress: () => NodeJS.ReadWriteStream & AsyncIterable<Buffer>; zstdDecompressSync: (b: Uint8Array) => Buffer;
  };
  const c = createZstdCompress();
  c.write(EXEMPLO.subarray(0, 60));
  c.end(EXEMPLO.subarray(60));
  const partes: Buffer[] = [];
  for await (const p of c) partes.push(p);
  const semTamanho = Buffer.concat(partes);
  assert.deepEqual(zstdDecompressSync(semTamanho), EXEMPLO);
  assert.equal(lerExtras(semTamanho), null, "sem tamanho declarado");
});

test("lixo nunca rebenta", () => {
  // Gerador simples e sempre igual (LCG), para o teste ser repetível.
  let s = 12345;
  const acaso = (n: number) => { s = (s * 1103515245 + 12345) & 0x7fffffff; return s % n; };
  for (let i = 0; i < 3000; i++) {
    const m: Record<number, number> = {};
    for (let k = 0; k <= acaso(6); k++) m[acaso(EXEMPLO.length)] = acaso(256);
    const e = lerExtrasDescomprimidos(com(m));
    if (e) {
      const colunas = [...Object.values(e.canais).flat(2), ...e.rivais.flatMap((r) => [r.t, r.kmh, r.acel, r.trav, r.mudanca].flat())];
      assert.ok(colunas.every((x) => x === null || Number.isFinite(x)));
    }
    const z = Buffer.from(EXEMPLO_ZSTD);
    z[acaso(z.length)] = acaso(256);
    lerExtras(z);
    lerExtras(Buffer.from(Array.from({ length: acaso(80) }, () => acaso(256))));
  }
});

test("só serve para a volta que tem o mesmo número e o mesmo tempo", () => {
  const e = lerExtrasDescomprimidos(EXEMPLO)!;
  assert.equal(saoDaVolta(e, { numero: 3, tempo_ms: 83456 }), true);
  assert.equal(saoDaVolta(e, { numero: 3, tempo_ms: 83457 }), false, "ficou de uma volta desfeita");
  assert.equal(saoDaVolta(e, { numero: 4, tempo_ms: 83456 }), false);
  assert.equal(saoDaVolta(e, { numero: 3, tempo_ms: null }), false);
  const semTempo = lerExtrasDescomprimidos(com({ 7: 0, 8: 0, 9: 0, 10: 0 }))!;
  assert.equal(saoDaVolta(semTempo, { numero: 3, tempo_ms: null }), true, "0 no ficheiro = null na volta");
});

test("sem os rivais: os canais do piloto ficam iguais e nada dos outros carros sai do servidor", () => {
  const so = semRivais(EXEMPLO);
  assert.ok(so);
  assert.equal(so.byteLength, 69);
  assert.deepEqual(lerExtrasDescomprimidos(so), { ...ESPERADO, rivais: [] });
  assert.equal(semRivais(so), so, "já não tinha rivais");
  assert.equal(EXEMPLO[17], 1, "o original não muda");
  // Só rivais, ou estragado: não há nada para mostrar.
  const soRival = Buffer.concat([EXEMPLO.subarray(0, 18), EXEMPLO.subarray(69)]);
  soRival.writeUInt16LE(0, 15);
  assert.equal(lerExtrasDescomprimidos(soRival)?.rivais.length, 1);
  assert.equal(semRivais(soRival), null);
  assert.equal(semRivais(EXEMPLO.subarray(0, 60)), null);
});
