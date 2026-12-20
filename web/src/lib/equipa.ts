/** Comparações da equipa: por pista, carro e condição, os colegas ordenados pela melhor
 *  volta do período, com a diferença para o mais rápido. */
import type { Periodo } from "./progresso.ts";

export type LinhaEquipa = {
  pista: string;
  carro: string;
  condicao: string;
  piloto: string;
  sou_eu: boolean;
  melhor_ms: number;
  voltas: number;
  /** Média das voltas até 107 % da melhor do piloto (ms). */
  media_ms: number | null;
};

export type Grupo = {
  pista: string;
  carro: string;
  condicao: string;
  pilotos: (LinhaEquipa & { posicao: number; atras_ms: number })[];
};

/** Início do período atual em UTC (AAAA-MM-DD), como `date_trunc` do Postgres (semana à segunda). */
export function inicioAtual(p: Periodo, agora: Date): string {
  const d = new Date(Date.UTC(agora.getUTCFullYear(), agora.getUTCMonth(), agora.getUTCDate()));
  if (p === "year") d.setUTCMonth(0, 1);
  else if (p === "month") d.setUTCDate(1);
  else d.setUTCDate(d.getUTCDate() - ((d.getUTCDay() + 6) % 7));
  return d.toISOString().slice(0, 10);
}

export function gruposEquipa(linhas: LinhaEquipa[]): Grupo[] {
  const g = new Map<string, LinhaEquipa[]>();
  for (const l of linhas) {
    if (!(l.melhor_ms > 0)) continue;
    const k = JSON.stringify([l.pista, l.carro, l.condicao]);
    g.set(k, [...(g.get(k) ?? []), l]);
  }
  return [...g.values()]
    .map((ls) => {
      ls.sort((a, b) => a.melhor_ms - b.melhor_ms || a.piloto.localeCompare(b.piloto));
      const lider = ls[0].melhor_ms;
      let pos = 0;
      return {
        pista: ls[0].pista,
        carro: ls[0].carro,
        condicao: ls[0].condicao,
        // Empate: a mesma posição.
        pilotos: ls.map((l, i) => {
          if (i === 0 || l.melhor_ms !== ls[i - 1].melhor_ms) pos = i + 1;
          return { ...l, posicao: pos, atras_ms: l.melhor_ms - lider };
        }),
      };
    })
    .sort((a, b) => b.pilotos.length - a.pilotos.length || a.pista.localeCompare(b.pista));
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
export function idValido(v: unknown): string | null {
  return typeof v === "string" && UUID.test(v) ? v.toLowerCase() : null;
}
