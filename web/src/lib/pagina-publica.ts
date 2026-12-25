// Página pública do piloto e classificações (passo 4.5, PLANO §4.12). Validação do que vem
// do endereço e do formulário das definições; quem decide o que é público é a base de dados.
import { carroF1Valido } from "./carros.ts";
import { NIVEIS, type Nivel } from "./licenca.ts";

/** Jogos com página pública: só o F1 25 por agora (pistas com identificador conhecido; o
 *  iRacing fica de fora até haver uma lista de pistas). */
export const JOGOS = ["f1-25"] as const;
export type Jogo = "f1-25" | "iracing";
export const CONDICOES_PUBLICAS = ["seco", "chuva-fraca", "chuva-forte"] as const;
export type CondicaoPublica = (typeof CONDICOES_PUBLICAS)[number];

/** Nome do jogo só em texto ("compatível com…"), sem marcas gráficas. */
export const NOME_JOGO: Record<Jogo, string> = { "f1-25": "F1 25", iracing: "iRacing" };

const um = <T extends string>(v: unknown, lista: readonly T[]): T | null =>
  typeof v === "string" && (lista as readonly string[]).includes(v) ? (v as T) : null;

/** Pista como vem da app ("pista:10" ou um nome): 1 a 60 caracteres, sem controlo. Não se
 *  apara: tem de ser igual à guardada. */
export function pistaValida(v: unknown): string | null {
  if (typeof v !== "string") return null;
  const p = v;
  return p.length >= 1 && p.length <= 60 && !/[\u0000-\u001f\u007f]/.test(p) ? p : null;
}

export type FiltrosClassificacao = { jogo: Jogo; carro: string; pista: string | null; condicao: CondicaoPublica | null; nivel: Nivel | null };

/** Filtros das classificações a partir do endereço (?jogo=&carro=&pista=&condicao=&nivel=). Um
 *  carro de cada vez: sem carro no endereço, o F1 de 2026. */
export function lerClassificacao(q: Record<string, string | string[] | undefined>): FiltrosClassificacao {
  const s = (k: string) => (typeof q[k] === "string" ? q[k] : undefined);
  return {
    jogo: um(s("jogo"), JOGOS) ?? "f1-25",
    carro: carroF1Valido(q.carro) ? q.carro : "f1",
    pista: pistaValida(s("pista")),
    condicao: um(s("condicao"), CONDICOES_PUBLICAS),
    nivel: um(s("nivel"), NIVEIS),
  };
}

export type Definicoes = {
  mostrar_melhor_volta: boolean;
  mostrar_ultima_volta: boolean;
  mostrar_licenca: boolean;
  mostrar_datas: boolean;
  mostrar_pais: boolean;
  todas_pistas: boolean;
  pistas_visiveis: string[];
};

/** Definições do formulário. Só aceita pistas por onde o piloto andou (`permitidas`). */
export function lerDefinicoes(dados: FormData, permitidas: ReadonlySet<string>): Definicoes {
  const sim = (k: string) => dados.get(k) === "1";
  const pistas = [...new Set(dados.getAll("pista").map(pistaValida).filter((p): p is string => !!p))]
    .filter((p) => permitidas.has(p))
    .slice(0, 300);
  return {
    mostrar_melhor_volta: sim("melhor"),
    mostrar_ultima_volta: sim("ultima"),
    mostrar_licenca: sim("licenca"),
    mostrar_datas: sim("datas"),
    mostrar_pais: sim("pais"),
    todas_pistas: sim("todas"),
    pistas_visiveis: pistas,
  };
}
