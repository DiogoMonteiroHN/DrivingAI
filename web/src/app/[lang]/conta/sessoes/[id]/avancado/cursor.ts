import { useSyncExternalStore } from "react";

/** O metro da pista onde está o cursor, o mesmo para todos os gráficos e para o mapa. Fora do
 *  estado do React de quem desenha: ao mexer só se atualizam as leituras e as linhas, nunca os
 *  traços. No máximo uma vez por imagem do ecrã. */
export type Cursor = { ler: () => number; mudar: (d: number) => void; subscrever: (f: () => void) => () => void };

export function criarCursor(inicial: number): Cursor {
  let d = inicial;
  let pedido = 0;
  const ouvintes = new Set<() => void>();
  return {
    ler: () => d,
    mudar(novo) {
      if (novo === d) return;
      d = novo;
      if (pedido) return;
      pedido = requestAnimationFrame(() => {
        pedido = 0;
        ouvintes.forEach((f) => f());
      });
    },
    subscrever(f) {
      ouvintes.add(f);
      return () => ouvintes.delete(f);
    },
  };
}

export const useCursor = (c: Cursor) => useSyncExternalStore(c.subscrever, c.ler, c.ler);
