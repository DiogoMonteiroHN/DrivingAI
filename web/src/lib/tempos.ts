/** Separador decimal de cada língua do site: vírgula em pt, br e es; ponto em en. */
export type Sep = "," | ".";

/** Tempo de volta em m:ss.mmm (ex.: 1:23.456, ou 1:23,456 com sep ","). Sem tempo: travessão. */
export function tempoVolta(ms: number | null | undefined, sep: Sep = "."): string {
  if (ms == null || !Number.isFinite(ms) || ms <= 0) return "—";
  ms = Math.round(ms);
  const m = Math.floor(ms / 60_000);
  const s = Math.floor((ms % 60_000) / 1000);
  const r = Math.round(ms % 1000);
  return `${m}:${String(s).padStart(2, "0")}${sep}${String(r).padStart(3, "0")}`;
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

/** Diferença para a melhor volta: "+0.345" (ou "—" sem tempo ou sem melhor). */
export function diferenca(ms: number | null, melhor: number | null, sep: Sep = "."): string {
  if (ms == null || melhor == null || ms <= 0) return "—";
  const d = Math.round(ms) - Math.round(melhor);
  if (d === 0) return `0${sep}000`;
  const s = segundosSemSinal(d, sep);
  return d > 0 ? `+${s}` : `−${s}`;
}

/** Uma diferença já calculada (ms) em segundos com sinal: "+0.345", "−0.045", "0.000". */
export function deltaMs(d: number | null | undefined, sep: Sep = "."): string {
  if (d == null || !Number.isFinite(d)) return "—";
  const r = Math.round(d);
  if (r === 0) return `0${sep}000`;
  const s = segundosSemSinal(r, sep);
  return r > 0 ? `+${s}` : `−${s}`;
}

/** |ms| em segundos com milésimas e o separador da língua: 345 → "0,345". */
export function segundosSemSinal(ms: number, sep: Sep = "."): string {
  return (Math.abs(Math.round(ms)) / 1000).toFixed(3).replace(".", sep);
}

/** Uma diferença em segundos, sem sinal: à décima ou, abaixo de 0,095 s, à centésima. null se
 *  arredondar para zero (não se diz). */
export function diferencaDita(ms: number, sep: Sep): string | null {
  const x = Math.abs(ms);
  const t = x >= 95 ? (Math.round(x / 100) / 10).toFixed(1) : (Math.round(x / 10) / 100).toFixed(2);
  return Number(t) === 0 ? null : t.replace(".", sep);
}

/** Uma medida com uma casa, ou com as que forem precisas para não dar zero (até três); "3,0" é "3". */
export function medidaDita(x: number, sep: Sep): string | null {
  const t = [10, 100, 1000].map((c) => Math.round(x * c) / c).find((v) => v !== 0);
  return t === undefined ? null : String(t).replace(".", sep);
}
