/** Programas de treinos livres (passo 3.4, PLANO §6D): tarefas concretas que o piloto faz
 *  nos treinos. Cada uma tem dois objetivos: o piloto evolui e o engenheiro conhece-o.
 *  Só se dá um programa como feito com dados medidos nas sessões (voltas, validade e
 *  microssetores); os que ainda precisam de dados que não guardamos ficam "em preparação".
 *  Sem rede e sem Supabase (testado com node --test). */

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

/** Os que já se conseguem verificar, pela ordem em que se sugerem. */
export const AVALIADOS: readonly IdPrograma[] = ["reconhecimento", "limites", "consistencia", "qualificacao", "simulacao"];

/** Critérios (os mesmos que se mostram ao piloto). */
export const CRITERIOS = {
  reconhecimento: { voltas: 3 },
  limites: { seguidas: 5 },
  consistencia: { seguidas: 5, margemMs: 300 },
  qualificacao: { validasMin: 3, margemMs: 300 },
  simulacao: { seguidas: 10, validasMin: 8 },
} as const;

export type VoltaPrograma = { numero: number; tempo_ms: number | null; valida: boolean; microsetores_ms: number[] | null };
export type SessaoPrograma = { id: string; created_at: string; pista: string; jogo: string; laps: VoltaPrograma[] };

/** O que ficou medido quando o programa foi feito (para mostrar e para o engenheiro). */
export type Detalhe =
  | { tipo: "voltas"; n: number }
  | { tipo: "seguidas"; de: number; ate: number }
  | { tipo: "variacao"; de: number; ate: number; maxMs: number }
  | { tipo: "ideal"; volta: number; faltaMs: number }
  | { tipo: "ritmo"; de: number; ate: number; quedaMs: number | null };

export type Feito = { sessao: string; pista: string; jogo: string; quando: string; detalhe: Detalhe };
export type Estado = { id: IdPrograma; avaliado: boolean; feito: Feito | null };

const comTempo = (v: VoltaPrograma) => typeof v.tempo_ms === "number" && Number.isFinite(v.tempo_ms) && v.tempo_ms > 0;
const valida = (v: VoltaPrograma) => v.valida && comTempo(v);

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

/** Avalia um programa numa sessão: o detalhe se ficou feito, ou null. */
export function avaliar(id: IdPrograma, s: SessaoPrograma): Detalhe | null {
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
          const maxMs = Math.round(Math.max(...janela.map((v) => Math.abs(v.tempo_ms! - m))));
          if (maxMs <= margemMs && (melhor === null || maxMs < melhor.maxMs)) {
            melhor = { de: janela[0].numero, ate: janela[k - 1].numero, maxMs };
          }
        }
      }
      return melhor ? { tipo: "variacao", ...melhor } : null;
    }
    case "qualificacao": {
      // Volta ideal: soma dos melhores microssetores das voltas válidas medidas por inteiro.
      const medidas = voltas.filter(
        (v) => valida(v) && Array.isArray(v.microsetores_ms) && v.microsetores_ms.length > 0 &&
          v.microsetores_ms.every((x) => Number.isInteger(x) && x >= 0) &&
          v.microsetores_ms.reduce((a, b) => a + b, 0) === v.tempo_ms,
      );
      if (medidas.length === 0) return null;
      const n = medidas[0].microsetores_ms!.length;
      const mesmas = medidas.filter((v) => v.microsetores_ms!.length === n);
      if (mesmas.length < CRITERIOS.qualificacao.validasMin) return null;
      const ideal = Array.from({ length: n }, (_, i) => Math.min(...mesmas.map((v) => v.microsetores_ms![i]))).reduce((a, b) => a + b, 0);
      const melhor = mesmas.reduce((a, b) => (b.tempo_ms! < a.tempo_ms! ? b : a));
      const faltaMs = melhor.tempo_ms! - ideal;
      return faltaMs <= CRITERIOS.qualificacao.margemMs ? { tipo: "ideal", volta: melhor.numero, faltaMs } : null;
    }
    case "simulacao": {
      const { seguidas: k, validasMin } = CRITERIOS.simulacao;
      for (const seq of sequencias(voltas, comTempo)) {
        for (let i = 0; i + k <= seq.length; i++) {
          const stint = seq.slice(i, i + k);
          const boas = stint.filter(valida);
          if (boas.length < validasMin) continue;
          // Queda de ritmo: média das 3 últimas válidas menos a das 3 primeiras (+ = mais lento).
          const quedaMs = boas.length >= 6
            ? Math.round(media(boas.slice(-3).map((v) => v.tempo_ms!)) - media(boas.slice(0, 3).map((v) => v.tempo_ms!)))
            : null;
          return { tipo: "ritmo", de: stint[0].numero, ate: stint[k - 1].numero, quedaMs };
        }
      }
      return null;
    }
    default:
      return null;
  }
}

/** O estado de cada programa: feito na primeira sessão (por data) que o cumpriu. */
export function estadoProgramas(sessoes: SessaoPrograma[]): Estado[] {
  const porData = [...sessoes].sort((a, b) => a.created_at.localeCompare(b.created_at));
  return PROGRAMAS.map((id) => {
    const avaliado = AVALIADOS.includes(id);
    let feito: Feito | null = null;
    if (avaliado) {
      for (const s of porData) {
        const detalhe = avaliar(id, s);
        if (detalhe) {
          feito = { sessao: s.id, pista: s.pista, jogo: s.jogo, quando: s.created_at, detalhe };
          break;
        }
      }
    }
    return { id, avaliado, feito };
  });
}

/** O próximo programa a sugerir: o primeiro (pela ordem) ainda por fazer, ou null. */
export function proximoPrograma(estados: Estado[]): IdPrograma | null {
  for (const id of AVALIADOS) {
    if (!estados.find((e) => e.id === id)?.feito) return id;
  }
  return null;
}

/** Os programas em texto curto (para o engenheiro do debrief os sugerir pelo nome). */
export function programasParaEngenheiro(estados: Estado[]): string {
  const desc: Record<IdPrograma, string> = {
    reconhecimento: "Track recognition: 3 valid laps",
    limites: "Track limits: 5 valid laps in a row",
    consistencia: "Consistency: 5 valid laps in a row, each within 0.3 s of their average",
    qualificacao: "Qualifying lap: best valid lap within 0.3 s of the session's ideal lap (at least 3 valid laps)",
    simulacao: "Race simulation: 10 laps in a row, at least 8 valid",
    travagem: "Braking calibration (not measurable yet)",
    pneus: "Tyre/fuel management (not measurable yet)",
    setupAB: "Setup A/B test (not measurable yet)",
    chuva: "Wet track (not measurable yet)",
  };
  return estados
    .map((e) => `- ${desc[e.id]}: ${!e.avaliado ? "not available" : e.feito ? `done on ${e.feito.quando.slice(0, 10)}` : "not done yet"}`)
    .join("\n");
}
