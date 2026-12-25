import { useEffect, useState } from "react";
import type { RespostaExtras } from "@/lib/extras-ecra";
import { lerExtrasDescomprimidos, MAX_EXTRAS_DESCOMPRIMIDO, type ExtrasFicheiro } from "@/lib/extras-formato";
import { pedir, type Resposta } from "./pedidos";

/** Os extras de uma sessão, pedidos uma vez cada: tudo menos os ficheiros, e o ficheiro de cada volta.
 *  Uma falha não fica guardada (pode-se tentar outra vez). */
export type Leitor = {
  tudo: () => Promise<Resposta<RespostaExtras>>;
  volta: (id: string) => Promise<Resposta<ExtrasFicheiro | null>>;
};

/** O corpo inteiro (vem em gzip), sem passar do maior ficheiro possível: o que vem da rede também se confere. */
async function lerCorpo(r: Response): Promise<Uint8Array> {
  const bocados: Uint8Array[] = [];
  let total = 0;
  const leitor = r.body?.pipeThrough(new DecompressionStream("gzip")).getReader();
  for (let x = await leitor?.read(); leitor && x && !x.done; x = await leitor.read()) {
    total += x.value.byteLength;
    if (total > MAX_EXTRAS_DESCOMPRIMIDO) {
      await leitor.cancel();
      throw new Error("extras: grande demais");
    }
    bocados.push(x.value);
  }
  const tudo = new Uint8Array(total);
  let o = 0;
  for (const b of bocados) {
    tudo.set(b, o);
    o += b.byteLength;
  }
  return tudo;
}

export function criarLeitor(url: string): Leitor {
  const guardado = new Map<string, Promise<Resposta<unknown>>>();
  function uma<T>(chave: string, pede: () => Promise<Resposta<T>>): Promise<Resposta<T>> {
    let p = guardado.get(chave) as Promise<Resposta<T>> | undefined;
    if (!p) {
      p = pede();
      guardado.set(chave, p);
      void p.then((r) => "falha" in r && guardado.delete(chave));
    }
    return p;
  }
  return {
    tudo: () => uma("", () => pedir<RespostaExtras>(url)),
    volta: (id) => uma(id, async () => {
      const r = await pedir(`${url}?volta=${id}`, undefined, async (x) => lerExtrasDescomprimidos(await lerCorpo(x)));
      // Sem ficheiro que sirva a esta volta: não é uma falha, é não haver.
      return "falha" in r && r.falha === "semFicheiro" ? { dados: null } : r;
    }),
  };
}

/** O ficheiro de uma volta: `undefined` ainda a carregar; `null` não há; "falhou" não se leu (com
 *  `tentar` pede-se outra vez). */
export function useVolta(leitor: Leitor, id: string | null): { ficheiro: ExtrasFicheiro | null | undefined | "falhou"; tentar: () => void } {
  const [lido, setLido] = useState<{ id: string; valor: ExtrasFicheiro | null | "falhou" } | null>(null);
  const [tentativa, setTentativa] = useState(0);
  useEffect(() => {
    if (!id) return;
    let vivo = true;
    void leitor.volta(id).then((r) => vivo && setLido({ id, valor: "falha" in r ? "falhou" : r.dados }));
    return () => {
      vivo = false;
    };
  }, [leitor, id, tentativa]);
  return {
    ficheiro: id === null ? null : lido?.id === id ? lido.valor : undefined,
    tentar: () => { setLido(null); setTentativa((n) => n + 1); },
  };
}
