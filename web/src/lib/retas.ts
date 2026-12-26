/** As retas de uma pista e a bateria em cada uma. Uma reta vai do ponto onde o piloto costuma ir a fundo à
 *  saída de uma curva até ao ponto onde costuma travar (ou levantar o pé) para a seguinte. A bateria vem dos
 *  ficheiros da própria sessão (docs/formatos/EXTRAS-DA-VOLTA.md), só os canais do carro do piloto; o tempo
 *  vem dos microssetores que ficam inteiros dentro da reta. Funções puras (node --test). */
import { meio, VAZIA_PCT } from "./carro-factos.ts";
import type { VoltaDebrief } from "./debrief.ts";
import type { Facto } from "./equipa-factos.ts";
import type { Coluna } from "./extras-formato.ts";

/** Em metros desde a meta; a reta da meta (`meta`) passa a linha, e o fim dela fica depois do comprimento
 *  da pista. `micros`: os microssetores inteiros lá dentro (a partir de `MICROS`, os da volta seguinte).
 *  `limpa`: não se sabe de nenhuma curva lá dentro; só nestas se comparam tempos. */
export type Reta = { de: number; ate: number; ini: number; fim: number; meta: boolean; limpa: boolean; micros: number[] };
export type VoltaReta = {
  numero: number; comprimentoM: number; passoM: number;
  ers_kj?: Coluna; mguk_kw?: Coluna; microsetores_ms: number[] | null;
};

/** Os bocados iguais em que a app divide cada volta (`DEFAULT_MICROSECTORS`, no agente). */
const MICROS = 24;
const VAZIA = VAZIA_PCT / 100;
/** Onde se vê se a bateria acabou: nestes metros antes de travar. */
const ANTES_DE_TRAVAR_M = 100;
/** Os últimos antes da travagem típica não contam: nas voltas em que travou mais cedo já está a carregar. */
const FOLGA_M = 25;
/** Voltas para falar de uma reta, e em cada grupo para comparar os tempos lá. */
const MIN_VOLTAS = 3;
/** O que se tem de ganhar na reta, e em que parte dos pares de voltas, para se dizer. */
const MIN_MS = 30;
const PARES_A_FAVOR = 0.9;
/** Mais longe do que isto em média, os grupos têm combustível e pneus diferentes. */
const MAX_ENTRE_VOLTAS = 2;
/** Menos diferença de bateria do que isto entre os grupos é a mesma coisa. */
const MIN_ENTRE_GASTOS = 0.05;

/** As retas desta pista, pelas medianas das voltas limpas. Uma curva sem travagem medida em metade delas não corta a
 *  reta: pode fazer-se a fundo, mas também pode ter ficado por medir, e então a "reta" tem uma travagem a meio que
 *  muda o tempo de volta para volta. Por isso a reta só é `limpa` se nenhuma volta mediu lá uma curva e, com os
 *  números `oficiais`, se não falta nenhum entre as duas. Uma curva sem o ponto de ir a fundo não começa nenhuma
 *  reta. Mais curta do que dois microssetores não entra: podia não ter nenhum inteiro. */
export function retas(limpas: Pick<VoltaDebrief, "corner_metrics">[], comprimentoM: number, oficiais = false): Reta[] {
  const chegam = Math.max(MIN_VOLTAS, limpas.length / 2);
  const medidas = limpas.flatMap((v) => v.corner_metrics ?? []);
  const por = new Map<number, { trava: number[]; fundo: number[] }>();
  for (const m of medidas) {
    const c = por.get(m.curva) ?? { trava: [], fundo: [] };
    if (m.travagem_m !== null) c.trava.push(m.travagem_m);
    if (m.aceleracao_m !== null) c.fundo.push(m.aceleracao_m);
    por.set(m.curva, c);
  }
  const curvas = [...por].filter(([, c]) => c.trava.length >= chegam)
    .map(([curva, c]) => ({ curva, trava: meio(c.trava)!, fundo: c.fundo.length >= chegam ? meio(c.fundo) : null })).sort((a, b) => a.trava - b.trava);
  const micro = comprimentoM / MICROS;
  const ultima = Math.max(0, ...por.keys());
  return curvas.length < 2 ? [] : curvas.flatMap((c, i): Reta[] => {
    const meta = i === curvas.length - 1;
    const seguinte = curvas[(i + 1) % curvas.length];
    const [ini, fim] = [c.fundo, meta ? seguinte.trava + comprimentoM : seguinte.trava];
    if (ini === null || ini < c.trava || fim - ini < 2 * micro) return [];
    const micros: number[] = [];
    for (let k = Math.ceil(ini / micro); (k + 1) * micro <= fim; k++) micros.push(k);
    // Na da meta, o que fica antes da linha e o que fica depois.
    const dentro = (m: number | null) => m !== null && [m, m + comprimentoM].some((x) => x > ini && x < fim);
    const semCurvas = !medidas.some((m) => m.curva !== c.curva && m.curva !== seguinte.curva && (dentro(m.travagem_m) || dentro(m.aceleracao_m)));
    const seguidas = meta ? c.curva === ultima && seguinte.curva === 1 : seguinte.curva === c.curva + 1;
    return [{ de: c.curva, ate: seguinte.curva, ini, fim, meta, limpa: semCurvas && (!oficiais || seguidas), micros }];
  });
}

type Passagem = { numero: number; desceu: number; vazia: boolean; ms: number | null };

/** O que a bateria desceu na reta (kJ, já com o que recupera pelo meio) e se chegou à travagem quase vazia.
 *  null: não se mediu. Um buraco a meio não estraga; nas pontas, ou em mais de um décimo, não se sabe. */
function passagem(r: Reta, v: VoltaReta, seguinte: VoltaReta | undefined, cheiaKj: number): Passagem | null {
  const em = (canal: "ers_kj" | "mguk_kw", m: number) => {
    const [volta, metro] = m < v.comprimentoM ? [v, m] : [seguinte, m - v.comprimentoM];
    return volta?.[canal]?.[Math.round(metro / volta.passoM)] ?? null;
  };
  const pontos: { m: number; kj: number | null; kw: number | null }[] = [];
  for (let m = r.ini; m <= r.fim; m += v.passoM) pontos.push({ m, kj: em("ers_kj", m), kw: em("mguk_kw", m) });
  const kj = pontos.map((p) => p.kj).filter((x) => x !== null);
  const [primeiro, ultimo] = [pontos[0]?.kj ?? null, pontos.at(-1)?.kj ?? null];
  if (primeiro === null || ultimo === null || kj.length < 0.9 * pontos.length) return null;
  // Com bateria a sobrar e a ajuda a acabar não se diz nada: no carro de 2026 é o jogo que a corta no fim
  // das retas.
  const topo = Math.max(1, ...pontos.map((p) => p.kw ?? 0));
  const fim = pontos.filter((p) => p.m > r.fim - FOLGA_M - ANTES_DE_TRAVAR_M && p.m <= r.fim - FOLGA_M);
  const vazia = fim.length > 0 && fim.every((p) => p.kj !== null && p.kj <= VAZIA * cheiaKj && (p.kw === null || p.kw <= 0.1 * topo));
  const tempos = r.micros.map((k) => {
    const ms = (k < MICROS ? v : seguinte)?.microsetores_ms;
    return ms?.length === MICROS ? ms[k % MICROS] : null;
  });
  const ms = tempos.length && !tempos.includes(null) ? (tempos as number[]).reduce((a, b) => a + b, 0) : null;
  return { numero: v.numero, desceu: primeiro - Math.min(...kj), vazia, ms };
}

/** O tempo que ganhou nessa reta nas voltas em que lá gastou mais bateria: a metade em que mais gastou contra
 *  a outra. null: não se sabe, que é diferente de não ter dado tempo. O cone de ar não se vê. */
function ganhouTempo(ps: Passagem[], cheiaKj: number): number | null {
  const o = ps.filter((p): p is Passagem & { ms: number } => p.ms !== null).sort((a, b) => b.desceu - a.desceu);
  const n = Math.floor(o.length / 2);
  if (n < MIN_VOLTAS) return null;
  const [mais, menos] = [o.slice(0, n), o.slice(-n)];
  const media = (g: typeof o) => g.reduce((a, p) => a + p.numero, 0) / n;
  if (Math.abs(media(mais) - media(menos)) > MAX_ENTRE_VOLTAS) return null;
  if (meio(mais.map((p) => p.desceu))! - meio(menos.map((p) => p.desceu))! < MIN_ENTRE_GASTOS * cheiaKj) return null;
  const pares = mais.flatMap((a) => menos.map((b) => b.ms - a.ms));
  const ms = Math.round(meio(pares)!);
  return ms >= MIN_MS && pares.filter((x) => x > 0).length >= PARES_A_FAVOR * pares.length ? ms : null;
}

/** Os factos das retas, com as voltas que se conseguiram ler. `cheiaKj`: o máximo que a bateria teve nesta
 *  sessão. Chegar ao fim da reta sem bateria só é assunto na `corrida`: em qualificação é o certo. */
export function factosRetas(rs: Reta[], lidas: VoltaReta[], cheiaKj: number, corrida: boolean): Facto[] {
  if (cheiaKj <= 0) return [];
  const por = new Map(lidas.map((v) => [v.numero, v]));
  const medidas = rs.map((r) => {
    const ps = lidas.flatMap((v) => passagem(r, v, por.get(v.numero + 1), cheiaKj) ?? []);
    return { r, ps, desceu: meio(ps.map((p) => p.desceu)) ?? 0, vazias: ps.filter((p) => p.vazia).length };
  }).filter((x) => x.ps.length >= MIN_VOLTAS);
  const factos: Facto[] = [];
  const junta = (chave: Facto["chave"], { r, ps }: (typeof medidas)[number], valores: Facto["valores"], importancia: Facto["importancia"]) =>
    factos.push({ especialista: "energia", chave, valores: { de: r.de, ate: r.ate, meta: r.meta ? 1 : 0, ...valores }, medidas: ps.length, importancia });

  // Com uma só reta medida não há "onde gastas mais".
  const [mais] = [...medidas].sort((a, b) => b.desceu - a.desceu);
  if (medidas.length >= 2 && mais.desceu >= VAZIA * cheiaKj) {
    junta("reta_gasta", mais, { pct: Math.round((mais.desceu / cheiaKj) * 100) }, 2);
    // Com uma curva lá dentro, o tempo mudava com ela e não com a bateria.
    const ms = mais.r.limpa ? ganhouTempo(mais.ps, cheiaKj) : null;
    if (ms !== null) junta("reta_tempo", mais, { ms }, 2);
  }
  const [vazia] = medidas.filter((x) => x.vazias >= MIN_VOLTAS && x.vazias * 2 >= x.ps.length)
    .sort((a, b) => b.vazias / b.ps.length - a.vazias / a.ps.length || (b.r.fim - b.r.ini) - (a.r.fim - a.r.ini));
  if (corrida && vazia) junta("reta_vazia", vazia, { n: vazia.vazias, total: vazia.ps.length }, 3);
  return factos;
}
