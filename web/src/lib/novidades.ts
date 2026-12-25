// Novidades do painel: contadores por módulo (Hub) e avisos (sino). Vêm da função
// minhas_novidades() do Supabase (migração 20261220002700_novidades.sql). Aqui só se lê
// e valida a resposta: o que não encaixa é ignorado (nunca rebenta a página).
import type { IdModulo } from "./modulos.ts";

export type TipoAviso = "licenca_nivel" | "pc_ligado" | "equipa_entrou" | "beta_decisao" | "recompensa" | "plano_pago" | "plano_acaba" | "livre_resolucao"
  | "chamada_teto";
export type Aviso = {
  id: number;
  tipo: TipoAviso;
  modulo: IdModulo;
  dados: Record<string, unknown>;
  criadoEm: string;
  lido: boolean;
};
export type Novidades = { modulos: Partial<Record<IdModulo, number>>; porLer: number; avisos: Aviso[] };

const MODULOS: readonly IdModulo[] = ["sessoes", "licenca", "equipa", "plano", "pcs", "admin"];
const TIPOS: readonly TipoAviso[] = ["licenca_nivel", "pc_ligado", "equipa_entrou", "beta_decisao", "recompensa", "plano_pago", "plano_acaba", "livre_resolucao", "chamada_teto"];

const contagem = (v: unknown) =>
  typeof v === "number" && Number.isFinite(v) && v > 0 ? Math.floor(v) : 0;

export const SEM_NOVIDADES: Novidades = { modulos: {}, porLer: 0, avisos: [] };

export function lerNovidades(raw: unknown): Novidades {
  if (!raw || typeof raw !== "object") return SEM_NOVIDADES;
  const r = raw as Record<string, unknown>;
  const modulos: Partial<Record<IdModulo, number>> = {};
  const m = (r.modulos && typeof r.modulos === "object" ? r.modulos : {}) as Record<string, unknown>;
  for (const id of MODULOS) {
    const n = contagem(m[id]);
    if (n > 0) modulos[id] = n;
  }
  const avisos: Aviso[] = [];
  for (const a of Array.isArray(r.avisos) ? r.avisos : []) {
    if (!a || typeof a !== "object") continue;
    const x = a as Record<string, unknown>;
    if (!Number.isSafeInteger(x.id) || !TIPOS.includes(x.tipo as TipoAviso)) continue;
    if (!MODULOS.includes(x.modulo as IdModulo) || typeof x.criado_em !== "string") continue;
    avisos.push({
      id: x.id as number,
      tipo: x.tipo as TipoAviso,
      modulo: x.modulo as IdModulo,
      dados: x.dados && typeof x.dados === "object" ? (x.dados as Record<string, unknown>) : {},
      criadoEm: x.criado_em,
      lido: x.lido === true,
    });
  }
  return { modulos, porLer: contagem(r.por_ler), avisos };
}

/** Texto de um aviso na língua do site, a partir dos modelos do dicionário. */
export function textoAviso(
  a: Aviso,
  modelos: Record<TipoAviso, string> & { plano_equipa?: string },
  niveis: Record<string, string>,
  data: (iso: string) => string = (iso) => iso.slice(0, 10),
): string {
  const texto = (v: unknown) => (typeof v === "string" ? v : "");
  if (a.tipo === "licenca_nivel") {
    const n = texto(a.dados.nivel);
    return modelos.licenca_nivel.replace("{nivel}", () => niveis[n] ?? n);
  }
  if (a.tipo === "equipa_entrou") return modelos.equipa_entrou.replace("{nome}", () => texto(a.dados.nome));
  if (a.tipo === "beta_decisao") {
    // Um modelo por decisão: beta_decisao (aceite), beta_recusado, beta_terminado.
    const e = texto(a.dados.estado);
    const m = modelos as Record<string, string>;
    return (e === "recusado" ? m.beta_recusado : e === "terminado" ? m.beta_terminado : undefined) ?? modelos.beta_decisao;
  }
  if (a.tipo === "recompensa") {
    // Um modelo por tipo (recompensa_convite, _campeonato, _desafio); recompensa é o geral.
    const m = modelos as Record<string, string>;
    const t = texto(a.dados.tipo);
    const dias = typeof a.dados.dias === "number" && Number.isInteger(a.dados.dias) ? String(a.dados.dias) : "";
    const pos = typeof a.dados.posicao === "number" && Number.isInteger(a.dados.posicao) ? String(a.dados.posicao) : "";
    const modelo = (["convite", "campeonato", "desafio"].includes(t) && (t === "convite" || pos) ? m[`recompensa_${t}`] : undefined)
      ?? modelos.recompensa;
    return modelo.replace("{dias}", () => dias).replace("{posicao}", () => pos);
  }
  if (a.tipo === "plano_pago" || a.tipo === "plano_acaba") {
    const ate = texto(a.dados.ate);
    return modelos[a.tipo].replace("{plano}", () => (a.dados.plano === "equipa" ? modelos.plano_equipa ?? "Equipa" : "Pro"))
      .replace("{data}", () => (Number.isNaN(Date.parse(ate)) ? "" : data(ate)));
  }
  if (a.tipo === "livre_resolucao") return modelos.livre_resolucao;
  if (a.tipo === "chamada_teto") {
    // As conversas por voz chegaram a esta percentagem do teto do mês (migração 20261220059000).
    const pct = a.dados.pct;
    return modelos.chamada_teto.replace("{pct}", () => (typeof pct === "number" && Number.isInteger(pct) ? String(pct) : ""));
  }
  return modelos.pc_ligado;
}
