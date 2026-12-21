// Biblioteca de setups (passo 2.8): filtros da página pública.
import { nomeParametro } from "./setup-ia.ts";

export const CONDICOES = ["seco", "chuva-fraca", "chuva-forte"] as const;
export const TIPOS = ["qualificacao", "corrida"] as const;
export const ORDENS = ["tempo", "avaliacao", "copias"] as const;

export type Filtros = {
  pista: string | null;
  condicao: (typeof CONDICOES)[number] | null;
  tipo: (typeof TIPOS)[number] | null;
  ordem: (typeof ORDENS)[number];
  /** Temperatura da pista (°C), intervalo; com ele só aparecem setups com temperatura. */
  tmin: number | null;
  tmax: number | null;
  /** "Do meu nível": só autores que mostram a licença com o nível de quem está a ver. */
  meuNivel: boolean;
};

/** Níveis da licença (os mesmos da base de dados, `licenses.nivel`). */
export const NIVEIS = ["kart", "iniciacao", "nacional", "internacional-c", "internacional-b", "internacional-a", "elite"] as const;

/** Um nível da licença válido, ou null. */
export function lerNivel(v: unknown): (typeof NIVEIS)[number] | null {
  return um(v, NIVEIS);
}

/** Temperatura da pista aceite (a mesma da base de dados). */
export const TEMP_MIN = -10;
export const TEMP_MAX = 70;

/** Um inteiro de -10 a 70 (texto do formulário ou do endereço), ou null. */
export function lerTemperatura(v: unknown): number | null {
  if (typeof v !== "string" || !/^-?\d{1,2}$/.test(v.trim())) return null;
  const n = Number(v.trim());
  return n >= TEMP_MIN && n <= TEMP_MAX ? n : null;
}

const um = <T extends string>(v: unknown, lista: readonly T[]): T | null =>
  typeof v === "string" && (lista as readonly string[]).includes(v) ? (v as T) : null;

/** Filtros do endereço, validados (o que não serve fica sem filtro). */
export function lerFiltros(q: Record<string, string | string[] | undefined>): Filtros {
  const p = typeof q.pista === "string" && /^\d{1,3}$/.test(q.pista) ? `pista:${Number(q.pista)}` : null;
  return {
    pista: p,
    condicao: um(q.condicao, CONDICOES),
    tipo: um(q.tipo, TIPOS),
    ordem: um(q.ordem, ORDENS) ?? "tempo",
    ...intervalo(lerTemperatura(q.tmin), lerTemperatura(q.tmax)),
    meuNivel: q.nivel === "meu",
  };
}

/** Intervalo por ordem (trocado se vier ao contrário). */
function intervalo(a: number | null, b: number | null): { tmin: number | null; tmax: number | null } {
  return a !== null && b !== null && a > b ? { tmin: b, tmax: a } : { tmin: a, tmax: b };
}

/** Valores de um setup para mostrar: [nome, valor] e [nome, [[sub, valor]]], por ordem. */
export function linhasDoSetup(v: unknown): [string, number | boolean | [string, number | boolean][]][] {
  if (!v || typeof v !== "object" || Array.isArray(v)) return [];
  const folha = (x: unknown): x is number | boolean => typeof x === "number" || typeof x === "boolean";
  const out: [string, number | boolean | [string, number | boolean][]][] = [];
  for (const [k, x] of Object.entries(v as Record<string, unknown>)) {
    if (folha(x)) out.push([k, x]);
    else if (x && typeof x === "object" && !Array.isArray(x)) {
      out.push([k, Object.entries(x as Record<string, unknown>).filter((e): e is [string, number | boolean] => folha(e[1]))]);
    }
  }
  return out;
}

/** Condição da sessão (a app envia `condicoes.inicio`) para a da biblioteca; null se não se sabe. */
export function condicaoDaSessao(condicoes: unknown): Filtros["condicao"] {
  if (!condicoes || typeof condicoes !== "object" || Array.isArray(condicoes)) return null;
  const c = condicoes as Record<string, unknown>;
  // Como `condicao_publica` na base de dados: `condicao` vazia cai para `inicio`, sem maiúsculas.
  const texto = (x: unknown) => (typeof x === "string" && x !== "" ? x.toLowerCase() : null);
  const v = texto(c.condicao) ?? texto(c.inicio);
  if (v === "seco-quente") return "seco";
  return um(v, CONDICOES);
}

/** Temperatura da pista da sessão (a app envia `condicoes.temperatura_pista` no F1 25), ou null. */
export function temperaturaDaSessao(condicoes: unknown): number | null {
  if (!condicoes || typeof condicoes !== "object" || Array.isArray(condicoes)) return null;
  const t = (condicoes as Record<string, unknown>).temperatura_pista;
  return typeof t === "number" && Number.isInteger(t) && t >= TEMP_MIN && t <= TEMP_MAX ? t : null;
}

/** Tipo de setup sugerido pelo tipo da sessão (treino e contra-relógio: o piloto escolhe). */
export function tipoDaSessao(tipoSessao: string): Filtros["tipo"] {
  if (tipoSessao === "qualificacao") return "qualificacao";
  if (tipoSessao === "corrida" || tipoSessao === "sprint") return "corrida";
  return null;
}

export type PedidoPartilha = {
  sessao: string;
  volta: number;
  condicao: (typeof CONDICOES)[number];
  tipo: (typeof TIPOS)[number];
  /** Indicada pelo piloto (opcional); se a sessão tiver a sua, a base de dados usa essa. */
  temperatura: number | null;
};

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** Pedido de "Partilhar este setup", validado; null se falta ou não serve alguma coisa. */
export function lerPartilha(dados: { get(k: string): unknown }): PedidoPartilha | null {
  const sessao = String(dados.get("sessao") ?? "").toLowerCase();
  const v = dados.get("volta");
  const volta = typeof v === "string" && /^\d{1,3}$/.test(v) ? Number(v) : NaN;
  const condicao = um(dados.get("condicao"), CONDICOES);
  const tipo = um(dados.get("tipo"), TIPOS);
  if (!UUID.test(sessao) || !Number.isInteger(volta) || volta < 0 || volta > 500 || !condicao || !tipo) return null;
  // Vazia: sem temperatura. Escrita mas fora do intervalo: o pedido não serve.
  const t = dados.get("temperatura");
  const vazia = t === null || t === undefined || (typeof t === "string" && t.trim() === "");
  const temperatura = vazia ? null : lerTemperatura(t);
  if (!vazia && temperatura === null) return null;
  return { sessao, volta, condicao, tipo, temperatura };
}

/** Id de um setup no formulário (uuid), ou null. */
export function lerIdSetup(v: unknown): string | null {
  const id = typeof v === "string" ? v.toLowerCase() : "";
  return UUID.test(id) ? id : null;
}

/** Tipo de setup do formulário (qualificação ou corrida), ou null. */
export function lerTipo(v: unknown): (typeof TIPOS)[number] | null {
  return um(v, TIPOS);
}

/** Nota de 1 a 5 do formulário, ou null. */
export function lerNota(v: unknown): number | null {
  const n = Number(v);
  return typeof v === "string" && Number.isInteger(n) && n >= 1 && n <= 5 ? n : null;
}

/** O setup em texto, uma linha por valor, para levar para o jogo (o F1 25 não importa ficheiros). */
export function textoDoSetup(v: unknown, nomes: Record<string, string>, sep: string): string {
  const nome = (k: string) => nomeParametro(k, nomes);
  const num = (x: number | boolean) => (typeof x === "boolean" ? (x ? "✓" : "—") : String(x).replace(".", sep));
  return linhasDoSetup(v)
    .map(([k, x]) =>
      Array.isArray(x) ? `${nome(k)}: ${x.map(([k2, y]) => `${nome(k2)} ${num(y)}`).join("; ")}` : `${nome(k)}: ${num(x)}`,
    )
    .join("\n");
}
