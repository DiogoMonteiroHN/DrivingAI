/** Tempo de volta em m:ss.mmm (ex.: 1:23.456). Sem tempo: travessão. */
export function tempoVolta(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms) || ms <= 0) return "—";
  ms = Math.round(ms);
  const m = Math.floor(ms / 60_000);
  const s = Math.floor((ms % 60_000) / 1000);
  const r = Math.round(ms % 1000);
  return `${m}:${String(s).padStart(2, "0")}.${String(r).padStart(3, "0")}`;
}

/** Melhor volta válida (com tempo oficial). */
export function melhorVolta(voltas: { tempo_ms: number | null; valida: boolean }[]): number | null {
  const t = voltas.filter((v) => v.valida && v.tempo_ms && v.tempo_ms > 0).map((v) => v.tempo_ms as number);
  return t.length ? Math.min(...t) : null;
}

/** "pista:5" → 5. É o formato que a app envia (o id da pista no jogo; PLANO §4.36): o
 *  nome atribui-se quando a tabela oficial de cada jogo estiver confirmada. */
export function idPista(p: string): number | null {
  const m = /^pista:(\d{1,5})$/.exec(p);
  return m ? Number(m[1]) : null;
}
