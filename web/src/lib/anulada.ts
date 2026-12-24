/** Onde o jogo anulou uma volta (`laps.anulada_m`, metros desde a meta) dito em curvas.
 *  Sem rede e sem Supabase (testado com node --test). */
import { aoLongo, escolherMapa, pontoPerto, type Mapa } from "./mapa.ts";

/** `inicio`: já começou anulada (a falta foi antes da meta ou logo a seguir). */
export type OndeAnulada = { tipo: "inicio" } | { tipo: "curva"; n: number } | { tipo: "km"; m: number };

/** O troço de uma curva na pista (m desde a meta): da travagem ao acelerador a fundo. Com
 *  `vertice`, só o mapa a tem (nenhuma volta da sessão a mediu): um bocado à volta do meio dela. */
export type ZonaCurva = { n: number; de: number; ate: number; vertice?: number };

type VoltaMedida = { corner_metrics: { curva: number; travagem_m?: number | null; aceleracao_m?: number | null }[] | null };

/** Até quantos metros depois de uma curva a falta ainda se diz dela (sair largo, e o jogo a
 *  demorar a anular). Mais longe do que isto diz-se só a distância. */
const DEPOIS_M = 120;
/** E antes dela (a travar mais cedo do que nas voltas medidas). */
const ANTES_M = 40;
/** Uma curva só com o vértice do mapa (sem medidas nesta sessão). */
const VERTICE_ANTES_M = 50;
const VERTICE_DEPOIS_M = 100;

const metros = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x) && x >= 0 && x <= 30_000;

function mediana(xs: number[]): number {
  const s = [...xs].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
}

/** Onde está cada curva da sessão, com os números da própria sessão (nem sempre seguidos): a
 *  mediana das medidas de todas as voltas; as curvas que só o mapa tem ficam pelo vértice. */
export function zonasDasCurvas(voltas: VoltaMedida[], mapa: Mapa | null): ZonaCurva[] {
  const medidas = new Map<number, { de: number[]; ate: number[] }>();
  for (const v of voltas) {
    for (const c of v.corner_metrics ?? []) {
      if (!metros(c.travagem_m) || !metros(c.aceleracao_m) || c.aceleracao_m < c.travagem_m) continue;
      const z = medidas.get(c.curva) ?? { de: [], ate: [] };
      z.de.push(c.travagem_m);
      z.ate.push(c.aceleracao_m);
      medidas.set(c.curva, z);
    }
  }
  const zonas: ZonaCurva[] = [...medidas].map(([n, z]) => ({ n, de: mediana(z.de), ate: mediana(z.ate) }));
  if (mapa) {
    // O contorno tem um ponto a cada 10 m de volta: a distância ao longo dele é a da volta.
    const ao = aoLongo(mapa.pts);
    for (const [n, x, z] of mapa.curvas) {
      if (medidas.has(n)) continue;
      const vertice = ao[pontoPerto(mapa.pts, x, z)];
      zonas.push({ n, de: Math.max(vertice - VERTICE_ANTES_M, 0), ate: vertice + VERTICE_DEPOIS_M, vertice });
    }
  }
  return zonas.sort((a, b) => a.de - b.de);
}

/** As zonas de uma sessão, com o mapa que a página dela mostra. A tabela das voltas e o debrief
 *  usam as mesmas: senão, davam curvas diferentes para a mesma volta anulada. */
export function zonasDaSessao(voltas: (VoltaMedida & Parameters<typeof escolherMapa>[0][number])[]): ZonaCurva[] {
  return zonasDasCurvas(voltas, escolherMapa(voltas)?.mapa ?? null);
}

/** Onde foi anulada, ou `null` se não se sabe (voltas antigas, app ligada a meio…). Dentro de
 *  uma curva é essa (em troços que se sobrepõem, a última onde o carro entrou); fora, a que
 *  acabou de passar (é de lá que vem a falta) ou, sem nenhuma perto, a que vem já a seguir;
 *  senão só a distância. */
export function ondeAnulada(m: number | null | undefined, zonas: ZonaCurva[]): OndeAnulada | null {
  if (!metros(m)) return null;
  if (m === 0) return { tipo: "inicio" };
  const dentro = zonas.filter((z) => z.de <= m && m <= z.ate);
  if (dentro.length > 0) return { tipo: "curva", n: dentro.reduce((a, b) => (b.de >= a.de ? b : a)).n };
  const passou = zonas.filter((z) => z.ate < m && m - z.ate <= DEPOIS_M).sort((a, b) => b.ate - a.ate)[0];
  const aSeguir = zonas.filter((z) => z.de > m && z.de - m <= ANTES_M).sort((a, b) => a.de - b.de)[0];
  const perto = passou ?? aSeguir;
  return perto ? { tipo: "curva", n: perto.n } : { tipo: "km", m };
}

/** Onde foi anulada, em texto ("Anulada na curva 4"), ou `null` se não se sabe. */
export function textoAnulada(o: OndeAnulada | null | undefined, t: { inicio: string; curva: string; km: string }, sep: "," | "."): string | null {
  if (!o) return null;
  if (o.tipo === "inicio") return t.inicio;
  return o.tipo === "curva" ? t.curva.replace("{n}", String(o.n)) : t.km.replace("{km}", quilometros(o.m, sep));
}

/** Quilómetros com uma casa: 2310 → "2,3" (nunca "0,0": perto da meta a volta já começou anulada). */
export function quilometros(m: number, sep: "," | "."): string {
  return (Math.max(m, 100) / 1000).toFixed(1).replace(".", sep);
}
