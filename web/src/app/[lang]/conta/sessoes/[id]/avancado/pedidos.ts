import type { TextosModo } from "../modo";

/** Tempo máximo à espera de uma resposta. */
const PEDIDO_MAX_MS = 20_000;

/** O que se pediu, ou porque é que não veio. `esperaS`: com pedidos a mais, quantos segundos faltam
 *  para o seguinte. */
export type Resposta<T> = { dados: T } | { falha: string; esperaS: number };

/** Um pedido às rotas do modo avançado. `ler`: como se lê uma resposta boa (senão, JSON). */
export async function pedir<T>(url: string, signal?: AbortSignal, ler?: (r: Response) => Promise<T>): Promise<Resposta<T>> {
  const c = new AbortController();
  const parar = () => c.abort();
  signal?.addEventListener("abort", parar);
  const relogio = setTimeout(parar, PEDIDO_MAX_MS);
  try {
    const r = await fetch(url, { signal: c.signal });
    if (r.ok) return { dados: ler ? await ler(r) : ((await r.json()) as T) };
    const { erro } = (await r.json()) as { erro?: string | null };
    return { falha: erro ?? "falhou", esperaS: Number(r.headers.get("Retry-After")) || 60 };
  } catch {
    return { falha: "falhou", esperaS: 0 };
  } finally {
    clearTimeout(relogio);
    signal?.removeEventListener("abort", parar);
  }
}

export const textoFalha = (f: string, t: TextosModo) => (f === "limite" ? t.limite : f === "sessao" || f === "2fa" ? t.sessao : t.falhou);
