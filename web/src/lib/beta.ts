// 4.7 Beta fechada: validação dos formulários (o servidor volta a validar tudo na base de dados).

export const JOGOS_BETA = ["f1-25", "iracing", "acc"] as const;
export type JogoBeta = (typeof JOGOS_BETA)[number];
export const NOME_JOGO_BETA: Record<JogoBeta, string> = { "f1-25": "F1 25", iracing: "iRacing", acc: "Assetto Corsa Competizione" };
export const AREAS_FEEDBACK = ["app", "engenheiro", "site", "voz", "outro"] as const;
export type AreaFeedback = (typeof AREAS_FEEDBACK)[number];
export const ESTADOS_BETA = ["pendente", "ativo", "recusado", "terminado"] as const;
export type EstadoBeta = (typeof ESTADOS_BETA)[number];

const INVISIVEIS = /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/;

/** Texto livre: sem espaços nas pontas, sem caracteres de controlo nem de direção, até `max`. */
export function textoValido(v: unknown, max: number, vazioOk: boolean): string | null {
  if (typeof v !== "string") return vazioOk ? "" : null;
  const t = v.trim();
  if (t.length > max || INVISIVEIS.test(t)) return null;
  if (!vazioOk && t.length === 0) return null;
  return t;
}

/** Inscrição: pelo menos um jogo da lista, consentimento marcado, motivo opcional até 500. */
export function lerInscricao(dados: FormData): { jogos: JogoBeta[]; motivo: string } | null {
  const jogos = [...new Set(dados.getAll("jogo").map(String))].filter((j): j is JogoBeta => (JOGOS_BETA as readonly string[]).includes(j));
  if (jogos.length === 0 || dados.get("consinto") !== "1") return null;
  const motivo = textoValido(dados.get("motivo"), 500, true);
  if (motivo === null) return null;
  return { jogos, motivo };
}

export function lerFeedback(dados: FormData): { area: AreaFeedback; texto: string } | null {
  const a = String(dados.get("area") ?? "");
  if (!(AREAS_FEEDBACK as readonly string[]).includes(a)) return null;
  const texto = textoValido(dados.get("texto"), 2000, false);
  return texto === null ? null : { area: a as AreaFeedback, texto };
}

/** Decisão do Super Admin: nome público, estado e (para aceitar) uma data AAAA-MM-DD. */
export function lerDecisao(dados: FormData): { nome: string; estado: "ativo" | "recusado" | "terminado"; ate: string | null } | null {
  const nome = String(dados.get("nome") ?? "");
  if (!/^[A-Za-z0-9_.-]{3,24}$/.test(nome)) return null;
  const e = String(dados.get("estado") ?? "");
  if (e !== "ativo" && e !== "recusado" && e !== "terminado") return null;
  if (e !== "ativo") return { nome, estado: e, ate: null };
  const ate = String(dados.get("ate") ?? "");
  // A data tem de existir (2027-02-31 não): ida e volta pelo calendário.
  const d = new Date(`${ate}T00:00:00Z`);
  if (!/^\d{4}-\d{2}-\d{2}$/.test(ate) || Number.isNaN(d.getTime()) || d.toISOString().slice(0, 10) !== ate) return null;
  return { nome, estado: e, ate };
}
