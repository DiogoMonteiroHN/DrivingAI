import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { zstdCompressSync } from "node:zlib";
import { lerVolta, lerVoltaDescomprimida, tempoEm, type Amostra } from "./volta-ficheiro.ts";
import {
  caminho, compararCurvas, maisVelocidade, medir, medirNoTroco, ondeMaisPerco, tracos, travaMaisTarde,
  trocosDaSessao, trocosDasMedidas, trocosDetetados,
} from "./duelo.ts";

/** Uma volta sintética de 1000 m com uma curva: trava em `trava` m, ápice em 450 m com
 *  `vmin` km/h, acelerador a fundo a partir de `acelera` m. Uma amostra por metro. */
function volta(trava = 300, vmin = 100, acelera = 500): Amostra[] {
  const s: Amostra[] = [];
  let t = 0;
  for (let d = 0; d <= 999; d++) {
    let kmh = 250;
    let trav = 0;
    let acel = 1;
    if (d >= trava && d < 450) {
      kmh = 250 - ((250 - vmin) * (d - trava)) / (450 - trava);
      trav = 0.8;
      acel = 0;
    } else if (d >= 450 && d < acelera) {
      kmh = vmin;
      acel = 0.4;
    } else if (d >= acelera && d < acelera + 200) {
      kmh = vmin + ((250 - vmin) * (d - acelera)) / 200;
    }
    if (d > 0) t += (1 / (kmh / 3.6)) * 1000;
    s.push({ d, t: Math.round(t), kmh, acel, trav, vol: 0, mudanca: 4 });
  }
  return s;
}

/** O mesmo formato que a app escreve (`lapfile::encode`), sem comprimir. */
function codificar(s: Amostra[], extra: Partial<{ comprimento: number; versao: number }> = {}): Uint8Array {
  const n = s.length;
  const b = new Uint8Array(22 + n * 14);
  const v = new DataView(b.buffer);
  b.set([..."LMLAP"].map((c) => c.charCodeAt(0)), 0);
  b[5] = extra.versao ?? 1;
  b[6] = 7;
  v.setUint32(7, s[n - 1].t, true);
  b[11] = 1;
  v.setUint16(12, 0, true);
  v.setFloat32(14, extra.comprimento ?? 1000, true);
  v.setUint32(18, n, true);
  let o = 22;
  for (const x of s) { v.setFloat32(o, x.d, true); o += 4; }
  let prev = 0;
  for (const x of s) { v.setUint32(o, x.t - prev, true); prev = x.t; o += 4; }
  for (const x of s) { v.setUint16(o, Math.round(x.kmh * 100), true); o += 2; }
  for (const x of s) b[o++] = Math.round(x.acel * 255);
  for (const x of s) b[o++] = Math.round(x.trav * 255);
  for (const x of s) b[o++] = Math.round(x.vol * 127) & 0xff;
  for (const x of s) b[o++] = x.mudanca & 0xff;
  return b;
}

test("lê o ficheiro da app (zstd) e recusa ficheiros estragados", () => {
  const s = volta();
  const v = lerVolta(zstdCompressSync(codificar(s)));
  assert.ok(v);
  assert.equal(v.numero, 7);
  assert.equal(v.valida, true);
  assert.equal(v.amostras.length, s.length);
  assert.equal(v.amostras[450].kmh, 100);
  assert.ok(Math.abs(v.amostras[350].trav - 0.8) < 0.01);
  assert.equal(lerVolta(new Uint8Array([1, 2, 3])), null);
  assert.equal(lerVoltaDescomprimida(codificar(s, { versao: 2 })), null);
  assert.equal(lerVoltaDescomprimida(codificar(s, { comprimento: 50_000 })), null);
  // Cortado ou com bytes a mais: recusado.
  const c = codificar(s);
  assert.equal(lerVoltaDescomprimida(c.slice(0, c.length - 1)), null);
  assert.equal(lerVoltaDescomprimida(new Uint8Array([...c, 0])), null);
});

test("lê um ficheiro escrito pela app (o mesmo que o teste da função volta-aberta lê)", () => {
  const f = new Uint8Array(readFileSync(new URL("../../../agent/crates/lapfile/exemplo.zst", import.meta.url)));
  const v = lerVolta(f);
  assert.ok(v);
  assert.deepEqual([v.numero, v.tempoMs, v.valida, v.boxes, v.flashbacks, v.comprimentoM], [7, 92_345, true, true, 2, 4000]);
  assert.equal(v.amostras.length, 40);
  assert.deepEqual([v.amostras[0].d, v.amostras[39].d, v.amostras[39].t], [0, 3900, 624]);
  assert.ok(Math.abs(v.amostras[0].trav - 0.8) < 0.01 && Math.abs(v.amostras[0].kmh - 160) < 0.01);
});

test("deita fora amostras fora da pista ou a andar para trás", () => {
  const s = volta().slice(0, 10);
  s[3] = { ...s[3], d: 2 };
  s[5] = { ...s[5], d: 5000 };
  const v = lerVoltaDescomprimida(codificar(s));
  assert.ok(v);
  assert.deepEqual(v.amostras.map((a) => a.d), [0, 1, 2, 4, 6, 7, 8, 9]);
});

test("troços a partir das medidas por curva, sem passar do fim da pista", () => {
  const t = trocosDasMedidas(
    [
      { curva: 2, travagem_m: 900, aceleracao_m: 990 },
      { curva: 1, travagem_m: 300, aceleracao_m: 500 },
      { curva: 3, travagem_m: null, aceleracao_m: 10 },
      { curva: 99, travagem_m: 1, aceleracao_m: 2 },
    ],
    1000,
  );
  assert.deepEqual(t, [
    { curva: 1, w0: 250, w1: 600 },
    { curva: 2, w0: 850, w1: 970 },
  ]);
});

test("numa chicane os troços não se sobrepõem", () => {
  const t = trocosDasMedidas(
    [
      { curva: 1, travagem_m: 300, aceleracao_m: 480 },
      { curva: 2, travagem_m: 520, aceleracao_m: 600 },
    ],
    3000,
  );
  assert.ok(t[0].w1 <= t[1].w0, JSON.stringify(t));
  assert.equal(t[0].w1, 475);
  assert.equal(t[1].w0, 475);
});

test("a melhor volta sem medidas usa os números das curvas da sessão, nunca 1, 2, 3…", () => {
  // Uma sessão real de Sakhir com números oficiais: a melhor volta foi a primeira (a referência,
  // sem medidas por curva); a segunda só tem três curvas e a terceira tem-nas todas.
  const m = (curva: number, travagem_m: number, aceleracao_m: number) => ({ curva, travagem_m, aceleracao_m });
  const poucas = [m(1, 588, 874), m(4, 1405, 1628), m(6, 1821, 2039)];
  const todas = [
    m(1, 584, 782), m(4, 1400, 1632), m(6, 1820, 2030), m(8, 2159, 2339),
    m(10, 2609, 2788), m(11, 3340, 3568), m(13, 4015, 4179), m(14, 4800, 4983),
  ];
  const n = (t: { curva: number }[]) => t.map((x) => x.curva);
  assert.deepEqual(n(trocosDaSessao([], [poucas, [], todas], 5412)), [1, 4, 6, 8, 10, 11, 13, 14]);
  // Com medidas próprias, são sempre essas (mesmo que outra volta tenha mais curvas).
  assert.deepEqual(trocosDaSessao(poucas, [todas], 5412), trocosDasMedidas(poucas, 5412));
  // Empate: a primeira da lista (a de preferência).
  assert.equal(trocosDaSessao([], [[m(1, 588, 874)], [m(1, 700, 900)]], 5412)[0].w0, 538);
  assert.deepEqual(trocosDaSessao([], [[], []], 5412), []);
});

test("uma travagem mal medida não encolhe o troço da curva (dados sintéticos)", () => {
  // Numa chicane, a volta 640 mediu a segunda travagem; as outras travam por volta dos 500 m.
  const medida = (travagem_m: number, vmin_kmh = 90) => ({ curva: 1, travagem_m, vmin_kmh, aceleracao_m: 720 });
  const outras = [498, 500, 502].map((x) => [medida(x)]);
  assert.deepEqual(trocosDaSessao([medida(640)], outras, 5000), [{ curva: 1, w0: 450, w1: 820 }]);
  // O mesmo quando a volta não tem medidas e servem as de outra, que pode ser a mal medida.
  assert.equal(trocosDaSessao([], [[medida(640)], ...outras], 5000)[0].w0, 450);
  // Se o resto da curva também mudou, ou sem voltas que cheguem, ficam as medidas da volta.
  assert.equal(trocosDaSessao([medida(640, 130)], outras, 5000)[0].w0, 590);
  assert.equal(trocosDaSessao([medida(640)], outras.slice(1), 5000)[0].w0, 590);
});

test("largar o travão um instante não muda o ponto de travagem (como na app 0.2.2)", () => {
  const onde = (s: Amostra[]) => medir(s, 450).travagemM;
  /** A volta com o travão largado de `de` a `ate`; `ganha`: quanto o carro acelera aí (km/h por metro). */
  const larga = (de: number, ate: number, ganha = 0) => volta(300).map((x) => (x.d < de ? x
    : { ...x, trav: x.d < ate ? 0 : x.trav, kmh: x.kmh + (Math.min(x.d, ate) - de) * ganha }));
  assert.equal(onde(volta(300)), 300);
  assert.equal(onde(larga(345, 350)), 300, "um instante");
  assert.equal(onde(larga(320, 379)), 300, "60 m do fim do primeiro toque ao segundo");
  assert.equal(onde(larga(320, 380)), 380, "mais do que isso já são duas travagens");
  assert.equal(onde(larga(345, 375, 2)), 375, "o carro ganhou velocidade: são duas travagens");
  // O mesmo com mais do que um toque pelo meio.
  assert.equal(onde(larga(345, 350).map((x) => (x.d >= 400 && x.d < 405 ? { ...x, trav: 0 } : x))), 300);
  // E no Duelo já não aparece como travar mais tarde do que o colega.
  const [c] = compararCurvas(volta(300), larga(345, 350), [{ curva: 1, w0: 250, w1: 600 }]);
  assert.equal(travaMaisTarde(c), 0);
});

test("duelo: com 100 m ou mais entre as travagens não se diz quem trava mais tarde", () => {
  const lado = (travagemM: number) => ({ travagemM, vminKmh: 90, aceleracaoM: 720, trocoMs: 9000 });
  const c = (eu: number, colega: number) => ({ curva: 1, eu: lado(eu), colega: lado(colega), perdaMs: 0 });
  assert.equal(travaMaisTarde(c(500, 599)), 99);
  assert.equal(travaMaisTarde(c(500, 600)), null);
  assert.equal(travaMaisTarde(c(600, 500)), null);
});

test("encontra a curva na volta como a app", () => {
  const t = trocosDetetados(volta(), 1000);
  assert.equal(t.length, 1);
  assert.equal(t[0].curva, 1);
  assert.equal(t[0].w0, 250);
  assert.equal(t[0].w1, 600);
});

test("compara as duas voltas nos mesmos troços", () => {
  const eu = volta(300, 100, 500);
  const colega = volta(320, 108, 490);
  const troco = { curva: 6, w0: 250, w1: 650 };
  const [c] = compararCurvas(eu, colega, [troco]);
  assert.equal(c.curva, 6);
  assert.equal(c.eu?.travagemM, 300);
  assert.equal(c.colega?.travagemM, 320);
  assert.equal(travaMaisTarde(c), 20);
  assert.equal(maisVelocidade(c), 8);
  assert.ok((c.perdaMs as number) > 0, "travar mais cedo e mais devagar perde tempo");
  const esperado = (tempoEm(eu, 650)! - tempoEm(eu, 250)!) - (tempoEm(colega, 650)! - tempoEm(colega, 250)!);
  assert.equal(c.perdaMs, Math.round(esperado));
  assert.equal(ondeMaisPerco([c])?.curva, 6);
  // Do lado dele, ganha.
  const [d] = compararCurvas(colega, eu, [troco]);
  assert.equal(d.perdaMs, -(c.perdaMs as number));
  assert.equal(ondeMaisPerco([d]), null);
});

test("não mede o que a volta não cobre nem estima", () => {
  const eu = volta();
  const curta = volta().filter((a) => a.d < 400);
  const [c] = compararCurvas(eu, curta, [{ curva: 1, w0: 250, w1: 600 }]);
  assert.equal(c.colega, null);
  assert.equal(c.perdaMs, null);
  // Já a travar no início do troço: não se sabe onde começou.
  assert.equal(medirNoTroco(eu, { curva: 1, w0: 420, w1: 600 }), null);
});

test("traços: só onde há dados das duas voltas", () => {
  const eu = volta();
  const colega = volta().filter((a) => a.d <= 500);
  const p = tracos(eu, colega, 1000, 100);
  assert.deepEqual(p.map((x) => x.d), [0, 100, 200, 300, 400, 500]);
  assert.equal(p[0].eu, 250);
  const c = caminho(tracos(eu, colega, 1000, 10).map((x) => ({ d: x.d, v: x.eu })), { largura: 100, altura: 50, maxD: 1000, maxV: 250 });
  assert.ok(c.startsWith("M0,0L1,0L2,0"));
  // Um buraco grande corta a linha.
  const b = caminho([{ d: 0, v: 1 }, { d: 200, v: 1 }], { largura: 100, altura: 10, maxD: 200, maxV: 1 });
  assert.equal(b, "M0,0M100,0");
});
