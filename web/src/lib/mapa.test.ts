// node --experimental-strip-types --test web/src/lib/mapa.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { colocarNumeros, desenho, escolherMapa, mapaValido, NUMEROS_LARGO, numerosEstreito, numerosOficiais, type Mapa } from "./mapa.ts";
import { projetar } from "./pista-real.ts";

const pts = Array.from({ length: 12 }, (_, i) => [Math.cos(i / 2) * 500, Math.sin(i / 2) * 250] as [number, number]);
const bom = { pts, curvas: [[1, 500, 0], [2, -500, 0]] };

test("regras do mapa", () => {
  assert.ok(mapaValido(bom));
  assert.ok(mapaValido({ pts, curvas: [] }));
  assert.ok(!mapaValido(null));
  assert.ok(!mapaValido({ pts: pts.slice(0, 9), curvas: [] }));
  assert.ok(!mapaValido({ pts: [...pts, [1, 2, 3]], curvas: [] }));
  assert.ok(!mapaValido({ pts: [...pts, ["1", 2]], curvas: [] }));
  assert.ok(!mapaValido({ pts: [...pts, [200_000, 2]], curvas: [] }));
  assert.ok(!mapaValido({ pts: [...pts, [Number.NaN, 2]], curvas: [] }));
  assert.ok(!mapaValido({ pts, curvas: [[1, 0, 0], [1, 1, 1]] }));
  assert.ok(!mapaValido({ pts, curvas: [[0, 0, 0]] }));
  assert.ok(!mapaValido({ pts, curvas: [[1.5, 0, 0]] }));
  assert.ok(!mapaValido({ pts }));
});

test("mapa da melhor volta válida; senão o mais recente", () => {
  const v = (numero: number, tempo_ms: number | null, valida: boolean, mapa: unknown) => ({ numero, tempo_ms, valida, mapa });
  assert.equal(escolherMapa([]), null);
  assert.equal(escolherMapa([v(1, 90_000, true, { pts: [] })]), null);
  assert.equal(escolherMapa([v(1, 90_000, true, bom), v(2, 89_000, true, bom), v(3, 88_000, false, bom)])?.volta, 2);
  assert.equal(escolherMapa([v(1, 90_000, false, bom), v(4, null, true, bom)])?.volta, 4);
});

test("desenho guarda a proporção e fica dentro da caixa", () => {
  const d = desenho(bom as never, 1000, 60);
  assert.equal(d.largura, 1000);
  assert.ok(d.altura < d.largura);
  const nums = d.contorno.split(/[ ,]/).map(Number);
  assert.ok(nums.every((n) => n >= 60 - 0.1 && n <= 1000 - 60 + 0.1));
  assert.deepEqual(d.curvas.map((c) => c.n), [1, 2]);
});

test("números oficiais: só quando a app o disse, exatamente, no F1 25", () => {
  assert.ok(numerosOficiais("f1-25", { inicio: "seco", curvas: "oficiais", temperatura_pista: 30 }));
  // As sessões de antes (sem o campo) e os outros jogos ficam com a numeração da app.
  assert.ok(!numerosOficiais("f1-25", { inicio: "seco" }));
  assert.ok(!numerosOficiais("iracing", { curvas: "oficiais" }));
  for (const c of [null, undefined, "oficiais", ["oficiais"], {}, { curvas: true }, { curvas: "Oficiais" }, { curvas: ["oficiais"] }, Object.create({ curvas: "oficiais" })]) {
    assert.ok(!numerosOficiais("f1-25", c));
  }
});

const ler = (f: string) => JSON.parse(readFileSync(new URL(`../../public/dados/${f}`, import.meta.url), "utf8"));
type Tabela = { pista: number; nome: string; comprimento_m: number; curvas_m: number[] };
/** Um mapa de cada pista com tabela: o traçado do OpenStreetMap com um ponto a cada 10 m e as
 *  curvas todas. A meta fica no primeiro ponto do traçado, que não é a verdadeira: para ver se
 *  os números cabem só interessam a forma da pista e as distâncias entre curvas. */
const mapas = (ler("curvas-oficiais.json").pistas as Tabela[]).map((tab) => {
  const real = ler("pistas-osm.json").pistas.find((x: { jogo: string; pista: number }) => x.jogo === "f1-25" && x.pista === tab.pista);
  const v = projetar(real.lonlat);
  const pts: [number, number][] = [];
  let resto = 0;
  v.forEach((a, i) => {
    const b = v[(i + 1) % v.length];
    const c = Math.hypot(b[0] - a[0], b[1] - a[1]);
    for (; resto < c; resto += 10) pts.push([a[0] + ((b[0] - a[0]) * resto) / c, a[1] + ((b[1] - a[1]) * resto) / c]);
    resto -= c;
  });
  const curvas = tab.curvas_m.map((m, i): [number, number, number] => [i + 1, ...pts[Math.round(m / 10) % pts.length]]);
  return { nome: tab.nome, mapa: { pts, curvas } satisfies Mapa };
});

test("os números das curvas nunca ficam uns por cima dos outros, nas 24 pistas", () => {
  assert.equal(mapas.length, 24);
  for (const { nome, mapa } of mapas) {
    assert.ok(mapaValido(mapa), nome);
    const d = desenho(mapa);
    // No telemóvel as letras ficam com 13 px ou mais no ecrã.
    const px = Math.min(324 / d.largura, 576 / d.altura);
    assert.ok(numerosEstreito(d).letraOutra * px >= 13, nome);
    for (const t of [NUMEROS_LARGO, numerosEstreito(d)]) {
      // Uma em cada duas com medidas (nos testes reais foram 8 em 15), e o pior caso: todas.
      for (const destaque of [(n: number) => n % 2 === 0, () => true]) {
        const ns = colocarNumeros(d, destaque, t);
        assert.deepEqual(ns.map((x) => x.n), mapa.curvas.map((c) => c[0]), nome);
        const m = (x: { destaque: boolean }) => (x.destaque ? t.caixa : t.outra) / 2;
        ns.forEach((a, i) => {
          assert.ok(a.em[0] >= m(a) - 0.1 && a.em[0] <= d.largura - m(a) + 0.1 && a.em[1] >= m(a) - 0.1 && a.em[1] <= d.altura - m(a) + 0.1, `${nome} ${a.n}: fora do quadro`);
          for (const b of ns.slice(i + 1)) {
            const longe = Math.max(Math.abs(a.em[0] - b.em[0]), Math.abs(a.em[1] - b.em[1]));
            assert.ok(longe >= m(a) + m(b) - 0.2, `${nome}: ${a.n} por cima da ${b.n}`);
          }
        });
      }
    }
  }
});

test("curvas longe umas das outras: em destaque em cima da curva, as outras ao lado", () => {
  const d = desenho(bom as never);
  const [a, b] = colocarNumeros(d, (n) => n === 1, NUMEROS_LARGO);
  assert.deepEqual(a.em, a.xy);
  assert.ok(a.destaque && !b.destaque);
  const longe = Math.hypot(b.em[0] - b.xy[0], b.em[1] - b.xy[1]);
  assert.ok(longe > NUMEROS_LARGO.outra / 2 && longe < 60, `${longe}`);
});
