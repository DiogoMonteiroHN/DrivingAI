// Cartões de feitos (4.3): identificação de um feito no endereço do cartão. Lógica sem Next,
// testada em Node; quem confirma que o feito é do próprio é o servidor (lib/feitos.ts).
import { PROGRAMAS, type IdPrograma } from "./programas.ts";

export type Feito =
  | { tipo: "licenca"; id: string }
  | { tipo: "programa"; id: IdPrograma }
  | { tipo: "ronda"; id: string };

/** Lê ?tipo=&id= (null se a forma não serve). */
export function lerFeito(tipo: unknown, id: unknown): Feito | null {
  if (typeof id !== "string" || id.length > 40) return null;
  if (tipo === "licenca" && id === "nivel") return { tipo, id };
  if (tipo === "programa" && (PROGRAMAS as readonly string[]).includes(id)) return { tipo, id: id as IdPrograma };
  if (tipo === "ronda" && /^[0-9]{1,12}-[0-9]{1,2}$/.test(id)) return { tipo, id };
  return null;
}

export const idRonda = (campeonato: number, numero: number) => `${campeonato}-${numero}`;

/** Texto que entra num cartão (nomes de campeonatos, pistas, programas): só caracteres que a
 *  fonte do cartão tem (latim, Latin-1 e Latin Extended-A, pontuação comum). Sem isto, o
 *  gerador de imagens iria buscar fontes ou emojis à internet. Corta com "…" acima de `max`. */
export function textoCartao(s: string, max = 70): string {
  const limpo = s.replace(/[^\u0020-\u007e\u00a0-\u017f\u2013\u2014\u2018\u2019\u201c\u201d\u2026\u00b7]/g, "").replace(/\s+/g, " ").trim();
  return limpo.length > max ? `${limpo.slice(0, max - 1).trimEnd()}…` : limpo;
}

/** Tamanho da letra do detalhe do cartão, para caber em poucas linhas. */
export const letraDetalhe = (t: string) => (t.length > 50 ? 56 : t.length > 28 ? 72 : 96);
