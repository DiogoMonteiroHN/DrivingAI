/** Programas de treinos livres (passo 3.4, PLANO §6D): tarefas concretas que o piloto faz
 *  nos treinos. Cada uma tem dois objetivos: o piloto evolui e o engenheiro conhece-o.
 *  Só se dá um programa como feito com dados medidos nas sessões (voltas, validade e
 *  microssetores); os que ainda precisam de dados que não guardamos ficam "em preparação".
 *  Sem rede e sem Supabase (testado com node --test). */
import type { Grelha, VoltaMicro } from "./microsetores.ts";

/** A grelha de microssetores da página da sessão (grelhaMicrosetores), passada de fora. */
export type FazGrelha = (voltas: VoltaMicro[]) => Grelha | null;

export const PROGRAMAS = [
  "reconhecimento",
  "limites",
  "consistencia",
  "qualificacao",
  "simulacao",
  "travagem",
  "pneus",
  "setupAB",
  "chuva",
] as const;
export type IdPrograma = (typeof PROGRAMAS)[number];

/** Os que se sugerem como próximo programa, por esta ordem. Têm de ser os mesmos da função
 *  `meu_programa_do_dia` da base de dados (o briefing em pista, com frase gravada por
 *  programa): mudar esta lista obriga a mudar a função e a gravar a frase. O de pneus e
 *  combustível precisa do consumo de cada volta, que a app envia desde o 3.4. Travagem,
 *  setup A/B e chuva (21/12) medem-se só na base de dados (`meus_programas_extra`). */
export const SUGERIDOS: readonly IdPrograma[] = [
  "reconhecimento", "limites", "consistencia", "qualificacao", "simulacao", "pneus", "travagem", "setupAB", "chuva",
];

/** Os que já se conseguem verificar (hoje, os mesmos que se sugerem). */
export const AVALIADOS: readonly IdPrograma[] = SUGERIDOS;

/** Os que a base de dados mede (os critérios estão na migração 20261220031000). */
export const DA_BASE: readonly IdPrograma[] = ["travagem", "setupAB", "chuva"];

/** Pontos que cada programa dá à licença, uma só vez por piloto. Quem os dá é o servidor
 *  (PONTOS.programa_cumprido em supabase/functions/_shared/licenca.ts; o teste confere que
 *  são iguais). Aqui só serve para o texto da página. */
export const PONTOS_PROGRAMA = 3;

/** Critérios (os mesmos que se mostram ao piloto). */
export const CRITERIOS = {
  reconhecimento: { voltas: 3 },
  limites: { seguidas: 5 },
  consistencia: { seguidas: 5, margemMs: 300 },
  qualificacao: { validasMin: 3, margemMs: 300 },
  simulacao: { seguidas: 10, validasMin: 8 },
  /** Gestão de pneus e combustível: um stint de voltas que contam a gastar menos do que as
   *  outras voltas que contam da mesma sessão (a base), sem perder muito ritmo. Valores
   *  escolhidos pelo Claude (21/12); o Diogo pode mudar. */
  pneus: { seguidas: 5, baseMin: 3, combustivelPct: 5, desgastePct: 10, perdaMaxMs: 1000 },
} as const;

export type VoltaPrograma = {
  numero: number;
  tempo_ms: number | null;
  valida: boolean;
  microsetores_ms: number[] | null;
  /** Combustível gasto na volta (kg) e subida do desgaste do pneu mais gasto (pontos %),
   *  medidos pela app (tabela lap_consumo). Sem medida (voltas antigas, outros jogos): null. */
  combustivel_kg?: number | null;
  desgaste_pct?: number | null;
  /** Composto visual dos pneus nessa volta (com o consumo); só se comparam voltas com o
   *  mesmo composto (macios contra duros pareceria poupança sem o ser). */
  composto?: number | null;
};
export type SessaoPrograma = { id: string; created_at: string; pista: string; jogo: string; laps: VoltaPrograma[] };

/** O que ficou medido quando o programa foi feito (para mostrar e para o engenheiro). */
export type Detalhe =
  | { tipo: "voltas"; n: number }
  | { tipo: "seguidas"; de: number; ate: number }
  | { tipo: "variacao"; de: number; ate: number; maxMs: number }
  | { tipo: "ideal"; volta: number; faltaMs: number }
  | { tipo: "ritmo"; de: number; ate: number; quedaMs: number }
  /** Poupança face à base, em % arredondada (null = essa medida não chegou ao critério ou
   *  não havia dados); perdaMs = média do stint menos a da base (+ = mais lento). */
  | { tipo: "poupanca"; de: number; ate: number; combustivelPct: number | null; desgastePct: number | null; perdaMs: number }
  /** Medidos pela base de dados: a curva e quantos metros mais tarde travou no fim; o item
   *  do setup que mudou e as voltas com cada setup; voltas seguidas em molhado. */
  | { tipo: "travagem"; curva: number; ganhoM: number }
  | { tipo: "setupAB"; item: string; voltasA: number; voltasB: number }
  | { tipo: "chuva"; n: number };

export type Feito = { sessao: string; pista: string; jogo: string; quando: string; detalhe: Detalhe };
export type Estado = { id: IdPrograma; avaliado: boolean; feito: Feito | null };

const comTempo = (v: VoltaPrograma) => typeof v.tempo_ms === "number" && Number.isFinite(v.tempo_ms) && v.tempo_ms > 0;
/** Volta que conta: válida, com o tempo oficial e medida por inteiro (microssetores que
 *  somam o tempo). A app nunca manda microssetores nas voltas de boxes (entrada e saída),
 *  nas de tempo estimado nem nas que têm buracos na telemetria, por isso essas não contam. */
const valida = (v: VoltaPrograma) => {
  const m = v.microsetores_ms;
  return v.valida && comTempo(v) && Array.isArray(m) && m.length >= 1 && m.length <= 100 &&
    m.every((x) => Number.isInteger(x) && x >= 0 && x <= 3_600_000) && m.reduce((a, b) => a + b, 0) === v.tempo_ms;
};

/** Sequências de voltas com números seguidos (1, 2, 3…) que cumprem `ok`. */
function sequencias(voltas: VoltaPrograma[], ok: (v: VoltaPrograma) => boolean): VoltaPrograma[][] {
  const out: VoltaPrograma[][] = [];
  let atual: VoltaPrograma[] = [];
  for (const v of voltas) {
    const segue = atual.length > 0 && v.numero === atual[atual.length - 1].numero + 1;
    if (ok(v) && (segue || atual.length === 0)) atual.push(v);
    else {
      if (atual.length) out.push(atual);
      atual = ok(v) ? [v] : [];
    }
  }
  if (atual.length) out.push(atual);
  return out;
}

const media = (xs: number[]) => xs.reduce((a, b) => a + b, 0) / xs.length;

/** Medida de consumo plausível (os mesmos limites da tabela lap_consumo). */
const medida = (x: number | null | undefined, max: number): x is number =>
  typeof x === "number" && Number.isFinite(x) && x >= 0 && x <= max;
const combustivel = (v: VoltaPrograma) => (medida(v.combustivel_kg, 10) ? v.combustivel_kg : null);
const desgaste = (v: VoltaPrograma) => (medida(v.desgaste_pct, 25) ? v.desgaste_pct : null);

const composto = (v: VoltaPrograma) =>
  typeof v.composto === "number" && Number.isInteger(v.composto) && v.composto >= 0 && v.composto <= 255 ? v.composto : null;

/** Quanto o stint poupa face à base numa medida (% da base), e quanto mais lento é, se o
 *  stint todo tem a medida e o mesmo composto, e pelo menos `baseMin` voltas da base têm a
 *  medida com esse composto. */
function poupanca(stint: VoltaPrograma[], resto: VoltaPrograma[], m: (v: VoltaPrograma) => number | null) {
  const c = composto(stint[0]);
  if (c === null || stint.some((v) => m(v) === null || composto(v) !== c)) return null;
  const base = resto.filter((v) => m(v) !== null && composto(v) === c);
  if (base.length < CRITERIOS.pneus.baseMin) return null;
  const mb = media(base.map((v) => m(v)!));
  if (!(mb > 0)) return null;
  return {
    pct: ((mb - media(stint.map((v) => m(v)!))) / mb) * 100,
    perdaMs: media(stint.map((v) => v.tempo_ms!)) - media(base.map((v) => v.tempo_ms!)),
  };
}

/** Avalia um programa numa sessão: o detalhe se ficou feito, ou null. */
export function avaliar(id: IdPrograma, s: SessaoPrograma, grelha: FazGrelha): Detalhe | null {
  const voltas = [...s.laps].sort((a, b) => a.numero - b.numero);
  switch (id) {
    case "reconhecimento": {
      const n = voltas.filter(valida).length;
      return n >= CRITERIOS.reconhecimento.voltas ? { tipo: "voltas", n } : null;
    }
    case "limites": {
      const k = CRITERIOS.limites.seguidas;
      const seq = sequencias(voltas, valida).find((x) => x.length >= k);
      return seq ? { tipo: "seguidas", de: seq[0].numero, ate: seq[k - 1].numero } : null;
    }
    case "consistencia": {
      const { seguidas: k, margemMs } = CRITERIOS.consistencia;
      let melhor: { de: number; ate: number; maxMs: number } | null = null;
      for (const seq of sequencias(voltas, valida)) {
        for (let i = 0; i + k <= seq.length; i++) {
          const janela = seq.slice(i, i + k);
          const m = media(janela.map((v) => v.tempo_ms!));
          const desvio = Math.max(...janela.map((v) => Math.abs(v.tempo_ms! - m)));
          // "A menos de 0,3 s": estritamente abaixo, sem arredondar antes de comparar.
          if (desvio < margemMs && (melhor === null || desvio < melhor.maxMs)) {
            melhor = { de: janela[0].numero, ate: janela[k - 1].numero, maxMs: desvio };
          }
        }
      }
      return melhor ? { tipo: "variacao", ...melhor, maxMs: Math.round(melhor.maxMs) } : null;
    }
    case "qualificacao": {
      // A mesma volta ideal da página da sessão (grelha de microssetores), só com voltas que contam.
      const g = grelha(voltas.filter(valida));
      if (!g || g.voltas.length < CRITERIOS.qualificacao.validasMin) return null;
      const melhor = g.voltas.reduce((a, b) => (b.ms.reduce((x, y) => x + y, 0) < a.ms.reduce((x, y) => x + y, 0) ? b : a));
      const faltaMs = g.melhorVolta - g.ideal;
      return faltaMs < CRITERIOS.qualificacao.margemMs ? { tipo: "ideal", volta: melhor.numero, faltaMs } : null;
    }
    case "simulacao": {
      const { seguidas: k, validasMin } = CRITERIOS.simulacao;
      for (const seq of sequencias(voltas, comTempo)) {
        for (let i = 0; i + k <= seq.length; i++) {
          const stint = seq.slice(i, i + k);
          const boas = stint.filter(valida);
          if (boas.length < validasMin) continue;
          // Queda de ritmo: média das 3 últimas que contam menos a das 3 primeiras (+ = mais
          // lento). Há sempre pelo menos 8 (validasMin), por isso as 3 e 3 não se sobrepõem.
          const quedaMs = Math.round(media(boas.slice(-3).map((v) => v.tempo_ms!)) - media(boas.slice(0, 3).map((v) => v.tempo_ms!)));
          return { tipo: "ritmo", de: stint[0].numero, ate: stint[k - 1].numero, quedaMs };
        }
      }
      return null;
    }
    case "pneus": {
      // O primeiro stint de voltas seguidas que contam que poupa combustível ou pneus face às
      // outras voltas que contam da sessão com o mesmo composto, sem perder mais do que
      // perdaMaxMs por volta.
      const { seguidas: k, combustivelPct, desgastePct, perdaMaxMs } = CRITERIOS.pneus;
      const boas = voltas.filter(valida);
      for (const seq of sequencias(voltas, valida)) {
        for (let i = 0; i + k <= seq.length; i++) {
          const stint = seq.slice(i, i + k);
          const resto = boas.filter((v) => !stint.includes(v));
          const c = poupanca(stint, resto, combustivel);
          const g = poupanca(stint, resto, desgaste);
          const cOk = c !== null && c.pct >= combustivelPct && c.perdaMs <= perdaMaxMs;
          const gOk = g !== null && g.pct >= desgastePct && g.perdaMs <= perdaMaxMs;
          if (!cOk && !gOk) continue;
          return {
            tipo: "poupanca",
            de: stint[0].numero,
            ate: stint[k - 1].numero,
            combustivelPct: cOk ? Math.round(c.pct) : null,
            desgastePct: gOk ? Math.round(g.pct) : null,
            perdaMs: Math.round((cOk ? c : g!).perdaMs),
          };
        }
      }
      return null;
    }
    default:
      return null;
  }
}

/** O estado de cada programa: feito na primeira sessão (por data) que o cumpriu. Os de
 *  DA_BASE vêm de `daBase` (lerProgramasDaBase). O de pneus
 *  e combustível só se avalia se alguma volta destas sessões tem consumo medido (a app só o
 *  mede no F1 25): sem isso fica "em preparação" e não se sugere (quem joga ACC ouvia todos
 *  os dias um programa que não consegue fazer). */
export function estadoProgramas(sessoes: SessaoPrograma[], grelha: FazGrelha, daBase: Estado[] = []): Estado[] {
  const porData = [...sessoes].sort((a, b) => a.created_at.localeCompare(b.created_at));
  const comConsumo = sessoes.some((s) => s.laps.some((v) => combustivel(v) !== null || desgaste(v) !== null));
  return PROGRAMAS.map((id) => {
    // Travagem, setup A/B e chuva: o estado vem da base de dados (sem ele, em preparação).
    if (DA_BASE.includes(id)) return daBase.find((e) => e.id === id) ?? { id, avaliado: false, feito: null };
    const avaliado = AVALIADOS.includes(id) && (id !== "pneus" || comConsumo);
    let feito: Feito | null = null;
    if (avaliado) {
      for (const s of porData) {
        const detalhe = avaliar(id, s, grelha);
        if (detalhe) {
          feito = { sessao: s.id, pista: s.pista, jogo: s.jogo, quando: s.created_at, detalhe };
          break;
        }
      }
    }
    return { id, avaliado, feito };
  });
}

/** O próximo programa a sugerir: o primeiro (pela ordem) ainda por fazer, ou null. Por
 *  defeito os SUGERIDOS (como o briefing em pista); a página do treino passa AVALIADOS,
 *  para nunca dizer "fizeste todos" com um medível por fazer. */
export function proximoPrograma(estados: Estado[], ordem: readonly IdPrograma[] = SUGERIDOS): IdPrograma | null {
  for (const id of ordem) {
    const e = estados.find((x) => x.id === id);
    // Um que ainda não se consegue medir para este piloto não se sugere.
    if (e && !e.avaliado) continue;
    if (!e?.feito) return id;
  }
  return null;
}

/** Os programas em texto curto (para o engenheiro do debrief os sugerir pelo nome, na língua
 *  do site, e saber quais já estão feitos). `data` formata a data como a página a mostra. */
export function programasParaEngenheiro(
  estados: Estado[],
  nomes: Record<string, { nome: string; objetivo: string }>,
  data: (iso: string) => string,
): string {
  return estados
    .map((e) => {
      const p = nomes[e.id];
      const estado = !e.avaliado ? "not measurable yet (do not suggest)" : e.feito ? `done on ${data(e.feito.quando)}` : "not done yet";
      return `- "${p?.nome ?? e.id}" (goal: ${p?.objetivo ?? "—"}): ${estado}`;
    })
    .join("\n");
}

const ITEM = /^[a-z0-9_]{1,40}$/;

/** A resposta de `meus_programas_extra()`, validada: um Estado por programa da base (linhas
 *  estranhas ficam "em preparação"; nunca se dá um programa como feito sem o detalhe). */
export function lerProgramasDaBase(v: unknown): Estado[] {
  if (!Array.isArray(v)) return [];
  const inteiro = (x: unknown, min: number, max: number) => Number.isInteger(x) && (x as number) >= min && (x as number) <= max;
  return v.flatMap((x): Estado[] => {
    if (!x || typeof x !== "object") return [];
    const o = x as Record<string, unknown>;
    const id = o.programa;
    if (typeof id !== "string" || !(DA_BASE as readonly string[]).includes(id) || typeof o.disponivel !== "boolean") return [];
    const d = (o.detalhe && typeof o.detalhe === "object" ? o.detalhe : null) as Record<string, unknown> | null;
    let detalhe: Detalhe | null = null;
    if (d && id === "travagem" && inteiro(d.curva, 1, 60) && typeof d.ganho_m === "number" && d.ganho_m >= 10 && d.ganho_m < 30000) {
      detalhe = { tipo: "travagem", curva: d.curva as number, ganhoM: d.ganho_m };
    } else if (d && id === "setupAB" && typeof d.item === "string" && ITEM.test(d.item) && inteiro(d.voltas_a, 3, 1000) && inteiro(d.voltas_b, 3, 1000)) {
      detalhe = { tipo: "setupAB", item: d.item, voltasA: d.voltas_a as number, voltasB: d.voltas_b as number };
    } else if (d && id === "chuva" && inteiro(d.voltas, 5, 1000)) {
      detalhe = { tipo: "chuva", n: d.voltas as number };
    }
    const feito = o.disponivel && detalhe && typeof o.sessao === "string" && typeof o.quando === "string"
      && typeof o.pista === "string" && typeof o.jogo === "string"
      ? { sessao: o.sessao, pista: o.pista, jogo: o.jogo, quando: o.quando, detalhe }
      : null;
    return [{ id: id as IdPrograma, avaliado: o.disponivel, feito }];
  });
}
