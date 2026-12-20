/** Licença do piloto (PLANO §4.11) para a página "A minha licença". A escada e os
 *  requisitos são os do servidor (supabase/functions/_shared/licenca.ts): um teste confirma
 *  que são iguais. Todos os números são PROPOSTA (afinam-se no beta). */

export const NIVEIS = ["kart", "iniciacao", "nacional", "internacional-c", "internacional-b", "internacional-a", "elite"] as const;
export type Nivel = (typeof NIVEIS)[number];

export type Requisitos = { pontos: number; seguranca_min: number; corridas_limpas: number };

export const REQUISITOS: Record<Nivel, Requisitos> = {
  kart: { pontos: 0, seguranca_min: 0, corridas_limpas: 0 },
  iniciacao: { pontos: 30, seguranca_min: 40, corridas_limpas: 2 },
  nacional: { pontos: 80, seguranca_min: 55, corridas_limpas: 5 },
  "internacional-c": { pontos: 160, seguranca_min: 65, corridas_limpas: 10 },
  "internacional-b": { pontos: 280, seguranca_min: 72, corridas_limpas: 18 },
  "internacional-a": { pontos: 450, seguranca_min: 80, corridas_limpas: 30 },
  elite: { pontos: 700, seguranca_min: 88, corridas_limpas: 50 },
};

export type Licenca = {
  nivel: string;
  pontos: number;
  seguranca: number | null;
  ritmo: number | null;
  consistencia: number | null;
  corridas_limpas: number;
};

export function nivelValido(n: unknown): Nivel {
  return NIVEIS.includes(n as Nivel) ? (n as Nivel) : "kart";
}

/** O que falta para o nível a seguir ao que está guardado (o servidor decide o nível). */
export function faltaPara(l: Licenca): { proximo: Nivel; pontos: number; seguranca: number | null; corridas_limpas: number } | null {
  const i = NIVEIS.indexOf(nivelValido(l.nivel));
  if (i === NIVEIS.length - 1) return null;
  const proximo = NIVEIS[i + 1];
  const r = REQUISITOS[proximo];
  const n = (x: number) => (Number.isFinite(x) ? x : 0);
  return {
    proximo,
    pontos: Math.max(0, r.pontos - n(l.pontos)),
    seguranca: l.seguranca === null || !Number.isFinite(l.seguranca) ? null : Math.max(0, r.seguranca_min - l.seguranca),
    corridas_limpas: Math.max(0, r.corridas_limpas - n(l.corridas_limpas)),
  };
}
