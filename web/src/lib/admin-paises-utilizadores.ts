// Super Admin → Países e Utilizadores: validação no servidor antes de chamar a base de dados
// (que volta a validar tudo). Funções puras, testadas em admin-paises-utilizadores.test.ts.

export const ESTADOS_PAIS = ["fechado", "espera", "aberto"] as const;
export type EstadoPais = (typeof ESTADOS_PAIS)[number];

const PAIS = /^[A-Z]{2}$/;
const ZONA = /^[a-z0-9-]{2,40}$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
// Controlo e caracteres de direção (os mesmos que public.texto_limpo recusa).
// deno-lint-ignore no-control-regex
const PROIBIDOS = /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/;

export const MIN_TERMO = 3;
export const MAX_TERMO = 254;
export const MAX_NOTAS = 2000;

export function estadoPais(v: unknown): EstadoPais | null {
  return typeof v === "string" && (ESTADOS_PAIS as readonly string[]).includes(v) ? (v as EstadoPais) : null;
}

/** Alvo de uma mudança de estado: um país (PT) ou uma zona (ue). */
export function alvoPais(v: unknown): string | null {
  if (typeof v !== "string") return null;
  return PAIS.test(v) || ZONA.test(v) ? v : null;
}

export function codigoPais(v: unknown): string | null {
  return typeof v === "string" && PAIS.test(v) ? v : null;
}

export function idConta(v: unknown): string | null {
  return typeof v === "string" && UUID.test(v) ? v : null;
}

/** Texto da pesquisa (e-mail ou nome público): 3 a 254 caracteres, sem controlo. */
export function termoPesquisa(v: unknown): string | null {
  if (typeof v !== "string") return null;
  const t = v.trim();
  if (t.length < MIN_TERMO || t.length > MAX_TERMO || PROIBIDOS.test(t)) return null;
  return t;
}

/** Notas fiscais: até 2000 caracteres; vazio apaga. CRLF passa a LF. */
export function notasPais(v: unknown): string | null {
  if (typeof v !== "string") return null;
  const t = v.replace(/\r\n?/g, "\n").trim();
  if (t.length > MAX_NOTAS || PROIBIDOS.test(t)) return null;
  return t;
}

export type Resultado = { id: string; nome_publico: string; email: string | null; plano: string; criado_em: string };

export type Ficha = {
  id: string; nome_publico: string; email: string | null; email_completo: boolean; lingua: string; pais: string | null; plano: string;
  plano_pago: boolean; criado_em: string; ultimo_acesso: string | null; dois_fatores: boolean;
  subscricao: { estado: string; plano: string; periodo: string | null; renova_em: string | null;
    cancelar_no_fim: boolean; lugares: number | null } | null;
  licenca: { nivel: string; pontos: number } | null;
  beta: { estado: string; acesso_ate: string | null } | null;
  equipas: { nome: string; papel: string; lugares: number; membros: number; desde: string }[];
};

/** Erro da base de dados → chave da mensagem. */
export function erroAdmin(code: string | undefined): "limite" | "invalido" | "geral" {
  if (code === "LR429") return "limite";
  if (code === "22023" || code === "23514" || code === "P0002") return "invalido";
  return "geral";
}
