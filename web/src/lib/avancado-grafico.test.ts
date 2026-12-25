import { test } from "node:test";
import assert from "node:assert/strict";
import {
  aQueAbre, area, centesimas, comprimir, curvaEm, curvaVizinha, difCurta, difDesde, escalaDif, expandir, fimDoTroco, indiceEm, janela, janelaDoTroco, linha, maisRapidas, marcas, noMapa, nomeDaCurva, numerosNaPista, trocoNoMapa, valorEm,
  type CurvaAvancada, type MapaAvancado,
} from "./avancado-grafico.ts";

test("comprimir e expandir: ida e volta, com os buracos no sítio", () => {
  const s = [100, 104, null, null, 98, 98, 0];
  assert.deepEqual(comprimir(s), [100, 4, null, null, -6, 0, -98]);
  assert.deepEqual(expandir(comprimir(s)), s);
});

test("as minhas outras sessões: por tempo, e a da mesma categoria de certeza nunca fica de fora", () => {
  const v = (ms: number, mesmaCategoria: boolean) => ({ id: String(ms), nome: "", ms, mesmaCategoria });
  const ids = (l: { id: string }[]) => l.map((x) => x.id);
  // Uma sessão antiga (categoria por confirmar) mais rápida: é a primeira, que leva "a tua melhor".
  const duas = maisRapidas([v(92_376, true), v(93_942, true), v(91_788, false), v(92_524, false)], 8);
  assert.deepEqual(ids(duas), ["91788", "92376", "92524", "93942"]);
  assert.equal(aQueAbre(duas)?.id, "92376");
  // Com o máximo cheio de confirmadas, a antiga mais rápida continua lá.
  const novas = Array.from({ length: 8 }, (_, i) => v(92_757 + i * 80, true));
  const cheia = maisRapidas([...novas, v(91_800, false)], 8);
  assert.deepEqual([cheia.length, cheia[0].id, aQueAbre(cheia)?.id], [8, "91800", "92757"]);
  // E ao contrário: oito antigas mais rápidas não tiram a única confirmada.
  const antigas = Array.from({ length: 8 }, (_, i) => v(91_000 + i * 80, false));
  const so = maisRapidas([v(95_000, true), ...antigas], 8);
  assert.deepEqual([so.length, so[0].id, so[7].id, aQueAbre(so)?.id], [8, "91000", "95000", "95000"]);
  // Sem nenhuma confirmada abre a mais rápida; sem voltas, nenhuma.
  assert.equal(aQueAbre(maisRapidas(antigas, 8))?.id, "91000");
  assert.deepEqual([maisRapidas([], 8), aQueAbre([])], [[], undefined]);
});

test("números das curvas: o nome diz as que se fazem juntas; as medidas vêm primeiro", () => {
  const c = (curva: number, apice: number, soNoMapa: boolean, com: CurvaAvancada["com"] = []) => ({ curva, apice, soNoMapa, com }) as CurvaAvancada;
  const curvas = [c(1, 736, false, [{ curva: 2, em: 829 }]), c(3, 940, true), c(10, 2747, false, [{ curva: 9, em: 2634 }])];
  assert.deepEqual(curvas.map(nomeDaCurva), ["1+2", "3", "9+10"]);
  assert.deepEqual(numerosNaPista(curvas).map((x) => [x.n, x.em, x.forte]), [[1, 736, true], [10, 2747, true], [2, 829, false], [3, 940, false], [9, 2634, false]]);
});

test("linha: metros no eixo, corta onde não há dados, degraus na mudança", () => {
  assert.equal(linha([0, 50, null, 100], 5, 0, 100), "M0,100L5,50M15,0");
  assert.equal(linha([3, 3, 4], 5, 0, 8, undefined, true), "M0,62.5H5H10V50");
  // Só a janela (mais um ponto para cada lado).
  assert.equal(linha([0, 10, 20, 30, 40, 50], 10, 0, 100, { de: 20, ate: 30 }), "M10,90L20,80L30,70L40,60");
});

test("área: fecha na base e recomeça depois de um buraco", () => {
  assert.equal(area([0, 100, null, 50], 5, 0, 100, 0), "M0,100L0,100L5,0L5,100ZM15,100L15,50L15,100Z");
});

test("janela: dentro da pista e nunca com menos de 40 m", () => {
  assert.deepEqual(janela(-50, 200, 1000), { de: 0, ate: 250 });
  assert.deepEqual(janela(900, 1100, 1000), { de: 800, ate: 1000 });
  assert.deepEqual(janela(510, 500, 1000), { de: 485, ate: 525 });
});

test("diferença desde um metro e a escala com o zero à vista", () => {
  assert.deepEqual(difDesde([0, 100, null, 250, 300], 5, 5), [-100, 0, null, 150, 200]);
  assert.deepEqual(difDesde([0, 100, null, 250, 300], 5, 10), [-250, -150, null, 0, 50]);
  const e = escalaDif([0, 200, 500], 5, { de: 0, ate: 10 });
  assert.deepEqual(e, { min: -60, max: 560 });
  // Diferenças de milésimas: 0,1 s de altura à mesma.
  const p = escalaDif([0, 4, 2], 5, { de: 0, ate: 10 });
  assert.ok(p.max - p.min >= 100 && p.min < 0 && p.max > 4);
});

test("troço ampliado: a diferença conta desde o princípio dele, não da margem", () => {
  // Uma reta dos 100 aos 300 m que custa 1 ms por metro, a seguir a uma curva que custou 3.
  const dif = Array.from({ length: 101 }, (_, i) => (i * 5 <= 100 ? i * 15 : 300 + (i * 5 - 100)));
  const j = janelaDoTroco({ w0: 100, w1: 300 }, 500);
  assert.deepEqual(j, { de: 50, ate: 350, desde: 100 });
  const vista = difDesde(dif, 5, j.desde ?? j.de);
  assert.deepEqual([vista[indiceEm(100, 5, 101)], vista[indiceEm(300, 5, 101)]], [0, 200]);
  // Encostado à meta a janela não sai da pista e o princípio do troço fica o mesmo.
  assert.deepEqual(janelaDoTroco({ w0: 20, w1: 120 }, 500), { de: 0, ate: 200, desde: 20 });
});

test("a diferença lê-se no metro exato, não no ponto mais perto da grelha", () => {
  // 10 ms por metro, com um troço dos 12 aos 33 m: custou 210 ms (na grelha de 5 m davam 200 ou 250).
  const dif = [0, 50, 100, 150, 200, 250, 300, 350];
  assert.equal(valorEm(dif, 5, 33), 330);
  assert.equal(valorEm(difDesde(dif, 5, 12), 5, 33), 210);
  // Fora da grelha vale a ponta; ao lado de um buraco, o ponto mais perto (que pode ser o buraco).
  assert.deepEqual([valorEm(dif, 5, -3), valorEm(dif, 5, 99)], [0, 350]);
  assert.deepEqual([valorEm([0, null, 100], 5, 1), valorEm([0, null, 100], 5, 4), valorEm([0, null, 100], 5, 9)], [0, null, 100]);
});

test("onde se lê o custo: o fim da curva é da curva, o fim da reta já não é da reta", () => {
  const curva = (n: number, w0: number, w1: number) => ({ curva: n, w0, w1 }) as CurvaAvancada;
  const curvas = [curva(1, 100, 200), curva(2, 200, 300), curva(3, 600, 700)];
  assert.equal(fimDoTroco(curvas, 200), 200);
  assert.equal(curvaEm(curvas, 200)?.curva, 1);
  assert.equal(fimDoTroco(curvas, 600), 599);
  assert.equal(curvaEm(curvas, 599), null);
});

test("marcas redondas e índice na grelha", () => {
  assert.deepEqual(marcas({ de: 0, ate: 5412 }), [0, 1000, 2000, 3000, 4000, 5000]);
  assert.deepEqual(marcas({ de: 1230, ate: 1530 }), [1250, 1300, 1350, 1400, 1450, 1500]);
  assert.equal(indiceEm(12, 5, 100), 2);
  assert.equal(indiceEm(9999, 5, 100), 99);
});

const M: MapaAvancado = { largura: 100, altura: 100, pts: [[0, 0], [100, 0], [100, 100], [0, 100]], d: [50, 350, 650, 950] };

test("ponto no mapa: entre pontos e a passar pela meta", () => {
  assert.deepEqual(noMapa(M, 200, 1200), [50, 0]);
  assert.deepEqual(noMapa(M, 650, 1200), [100, 100]);
  // Do último ponto (950 m) ao primeiro (50 m da volta seguinte) vão 300 m; a meta está aos 250.
  assert.deepEqual(noMapa(M, 1100, 1200), [0, 50]);
  const [x, y] = noMapa(M, 0, 1200);
  assert.ok(x === 0 && Math.abs(y - 100 / 6) < 1e-9);
  assert.deepEqual(trocoNoMapa(M, { de: 200, ate: 500 }, 1200), [[50, 0], [100, 0], [100, 50]]);
});

test("curva neste metro, a seguinte e a anterior", () => {
  const c = (curva: number, w0: number, w1: number) => ({ curva, w0, w1 }) as CurvaAvancada;
  const l = [c(1, 100, 200), c(2, 200, 300), c(3, 600, 700)];
  assert.equal(curvaEm(l, 150)?.curva, 1);
  assert.equal(curvaEm(l, 400), null);
  assert.equal(curvaVizinha(l, 150, 1)?.curva, 2);
  assert.equal(curvaVizinha(l, 400, 1)?.curva, 3);
  assert.equal(curvaVizinha(l, 650, 1)?.curva, 1);
  assert.equal(curvaVizinha(l, 250, -1)?.curva, 1);
  assert.equal(curvaVizinha(l, 400, -1)?.curva, 2);
  assert.equal(curvaVizinha(l, 50, -1)?.curva, 3);
  assert.equal(curvaVizinha([], 0, 1), null);
});

test("segundos curtos: arredonda e leva sinal", () => {
  assert.equal(centesimas(296, ","), "0,30");
  assert.deepEqual([296, -80, 14, -19, 12_345].map((x) => difCurta(x, ".")), ["+0.30", "−0.08", "±0.01", "±0.02", "+12.35"]);
});
