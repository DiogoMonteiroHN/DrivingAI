// Recompensas por convites e prémios (migração 20261220047000): dias de Pro grátis. Aqui só
// se lê e valida o que vem da base de dados (minhas_recompensas, recompensas_publicas) e se
// montam os textos; o que não encaixa é ignorado (nunca rebenta a página). Os valores vêm
// sempre do Super Admin: nada é inventado aqui.

export type TipoRecompensa = "convite" | "campeonato" | "desafio";
const TIPOS: readonly TipoRecompensa[] = ["convite", "campeonato", "desafio"];

export type Recompensa = {
  tipo: TipoRecompensa;
  dias: number;
  inicio: string;
  ate: string;
  posicao: number | null;
  ronda: number | null;
  descricao: string | null;
};

/** Regras de uma recompensa ligada (recompensas_publicas). */
export type Regra = {
  tipo: TipoRecompensa;
  dias: number;
  topN: number | null;
  minParticipantes: number | null;
  limite30Dias: number | null;
  diasPagosMin: number | null;
  ligadoDesde: string;
};

const inteiro = (v: unknown, min: number, max: number): number | null =>
  typeof v === "number" && Number.isInteger(v) && v >= min && v <= max ? v : null;
const data = (v: unknown): string | null =>
  typeof v === "string" && !Number.isNaN(Date.parse(v)) ? v : null;
const tipo = (v: unknown): TipoRecompensa | null => (TIPOS.includes(v as TipoRecompensa) ? (v as TipoRecompensa) : null);

export function lerRecompensas(raw: unknown): Recompensa[] {
  const out: Recompensa[] = [];
  for (const r of Array.isArray(raw) ? raw : []) {
    if (!r || typeof r !== "object") continue;
    const x = r as Record<string, unknown>;
    const t = tipo(x.tipo);
    const dias = inteiro(x.dias, 1, 365);
    const inicio = data(x.inicio);
    const ate = data(x.ate);
    if (!t || dias === null || !inicio || !ate) continue;
    out.push({
      tipo: t,
      dias,
      inicio,
      ate,
      posicao: inteiro(x.posicao, 1, 10),
      ronda: inteiro(x.ronda, 1, 50),
      descricao: typeof x.descricao === "string" ? x.descricao.slice(0, 80) : null,
    });
  }
  return out;
}

export function lerRegras(raw: unknown): Partial<Record<TipoRecompensa, Regra>> {
  const out: Partial<Record<TipoRecompensa, Regra>> = {};
  for (const r of Array.isArray(raw) ? raw : []) {
    if (!r || typeof r !== "object") continue;
    const x = r as Record<string, unknown>;
    const t = tipo(x.tipo);
    const dias = inteiro(x.dias, 1, 365);
    const desde = data(x.ligado_desde);
    if (!t || dias === null || !desde) continue;
    const regra: Regra = {
      tipo: t,
      dias,
      topN: inteiro(x.top_n, 1, 10),
      minParticipantes: inteiro(x.min_participantes, 2, 10000),
      limite30Dias: inteiro(x.limite_30_dias, 1, 100),
      diasPagosMin: inteiro(x.dias_pagos_min, 14, 90),
      ligadoDesde: desde,
    };
    // Sem os valores que a regra precisa, não se mostra (o texto ficava incompleto).
    if (t === "convite" ? regra.limite30Dias === null || regra.diasPagosMin === null
      : regra.topN === null || regra.minParticipantes === null) continue;
    out[t] = regra;
  }
  return out;
}

/** Até quando o piloto tem Pro pelas recompensas (null = nada a correr agora). */
export function proAte(lista: Recompensa[], agora = Date.now()): string | null {
  // Só se houver uma a correr agora (uma que começa depois do período já pago ainda não conta).
  if (!lista.some((r) => Date.parse(r.inicio) <= agora && Date.parse(r.ate) > agora)) return null;
  let fim: string | null = null;
  for (const r of lista) if (!fim || Date.parse(r.ate) > Date.parse(fim)) fim = r.ate;
  return fim;
}

/** Substitui {chave} pelos valores (funções de substituição: um valor com "$&" fica igual). */
export function preencher(modelo: string, valores: Record<string, string | number>): string {
  return modelo.replace(/\{([a-zA-Z0-9]+)\}/g, (m, k: string) => (k in valores ? String(valores[k]) : m));
}

/** Texto de uma regra ligada (para a página de convites, do desafio e dos campeonatos). */
export function textoRegra(regra: Regra, modelos: Record<TipoRecompensa, string>, dataDesde: string): string {
  return preencher(modelos[regra.tipo], {
    dias: regra.dias,
    top: regra.topN ?? "",
    min: regra.minParticipantes ?? "",
    limite: regra.limite30Dias ?? "",
    pagos: regra.diasPagosMin ?? "",
    desde: dataDesde,
  });
}

/** Formulário do Super Admin → argumentos de recompensas_definir. Vazio = por definir (null).
 *  Só números inteiros dentro dos limites da base de dados; os campos que não se aplicam ao
 *  tipo vão sempre vazios. null = formulário inválido. */
export type DefinicaoRecompensa = {
  p_tipo: TipoRecompensa;
  p_ligado: boolean;
  p_dias: number | null;
  p_top_n: number | null;
  p_min_participantes: number | null;
  p_limite_30_dias: number | null;
  p_dias_pagos_min: number | null;
};

function campo(v: FormDataEntryValue | null, min: number, max: number): number | null | undefined {
  const t = typeof v === "string" ? v.trim() : "";
  if (t === "") return null;
  if (!/^\d{1,5}$/.test(t)) return undefined;
  const n = Number(t);
  return n >= min && n <= max ? n : undefined;
}

export function lerDefinicao(dados: FormData): DefinicaoRecompensa | null {
  const t = tipo(dados.get("tipo"));
  if (!t) return null;
  const ligado = dados.get("ligado") === "sim";
  const dias = campo(dados.get("dias"), 1, 365);
  const convite = t === "convite";
  const top = convite ? null : campo(dados.get("top"), 1, 10);
  const min = convite ? null : campo(dados.get("min"), 2, 10000);
  const limite = convite ? campo(dados.get("limite"), 1, 100) : null;
  const pagos = convite ? campo(dados.get("pagos"), 14, 90) : null;
  if ([dias, top, min, limite, pagos].some((x) => x === undefined)) return null;
  return {
    p_tipo: t,
    p_ligado: ligado,
    p_dias: dias ?? null,
    p_top_n: top ?? null,
    p_min_participantes: min ?? null,
    p_limite_30_dias: limite ?? null,
    p_dias_pagos_min: pagos ?? null,
  };
}
