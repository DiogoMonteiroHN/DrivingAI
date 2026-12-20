import type { Sep } from "./tempos.ts";
/** Microsetores de uma sessão: a grelha por volta e a volta ideal (soma dos melhores). */

export type VoltaMicro = {
  numero: number;
  valida: boolean;
  tempo_ms: number | null;
  microsetores_ms: number[] | null;
};

export type Grelha = {
  /** Quantos microsetores tem cada volta. */
  n: number;
  /** O melhor tempo de cada microsetor (ms). */
  melhores: number[];
  /** Soma dos melhores (ms). */
  ideal: number;
  /** Melhor volta entre as da grelha (ms). */
  melhorVolta: number;
  /** As voltas da grelha, por número. */
  voltas: { numero: number; ms: number[] }[];
};

/** As mesmas regras da base de dados (volta a verificar-se aqui: nada estranho no ecrã). */
function microsetoresOk(v: VoltaMicro): v is VoltaMicro & { tempo_ms: number; microsetores_ms: number[] } {
  const m = v.microsetores_ms;
  if (!v.valida || !Array.isArray(m) || v.tempo_ms == null) return false;
  if (m.length < 1 || m.length > 100) return false;
  if (!m.every((x) => Number.isInteger(x) && x >= 0 && x <= 3_600_000)) return false;
  return m.reduce((a, b) => a + b, 0) === v.tempo_ms;
}

/** Só voltas válidas com microsetores medidos. Se houver voltas com contagens diferentes,
 *  fica a contagem com mais voltas (só se comparam microsetores iguais). */
export function grelhaMicrosetores(voltas: VoltaMicro[]): Grelha | null {
  const boas = voltas.filter(microsetoresOk);
  if (boas.length === 0) return null;
  const contagens = new Map<number, number>();
  for (const v of boas) contagens.set(v.microsetores_ms.length, (contagens.get(v.microsetores_ms.length) ?? 0) + 1);
  const [n] = [...contagens].sort((a, b) => b[1] - a[1] || b[0] - a[0])[0];
  const grelha = boas.filter((v) => v.microsetores_ms.length === n).sort((a, b) => a.numero - b.numero);
  const melhores = Array.from({ length: n }, (_, i) => Math.min(...grelha.map((v) => v.microsetores_ms[i])));
  return {
    n,
    melhores,
    ideal: melhores.reduce((a, b) => a + b, 0),
    melhorVolta: Math.min(...grelha.map((v) => v.tempo_ms)),
    voltas: grelha.map((v) => ({ numero: v.numero, ms: v.microsetores_ms })),
  };
}

/** Um microsetor em segundos: 3412 → "3.412" (ou "3,412" com sep ","). */
export function segundos(ms: number, sep: Sep = "."): string {
  return (Math.round(ms) / 1000).toFixed(3).replace(".", sep);
}
