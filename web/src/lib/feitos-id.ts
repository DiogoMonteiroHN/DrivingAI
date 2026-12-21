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
