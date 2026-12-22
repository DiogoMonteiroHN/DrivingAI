"use client";

import { useRouter } from "next/navigation";
import { useEffect } from "react";
import { perguntarPeloPagamento } from "./acoes";

// O servidor aceita 40 pedidos por piloto em 10 min: de 30 em 30 s são 20, e sobra para o botão.
const DE_QUANTO_EM_QUANTO = 30_000;
const DURANTE = 20 * 60_000;
const ESPACO = 12_000;

/** Com um pagamento à espera, pergunta sozinha se já está pago e volta a ler a página: o plano
 *  fica ativo sem o piloto carregar em nada, mesmo que o aviso do fornecedor se atrase. Só com a
 *  página à vista, até 20 min; ao voltar a ela (depois de pagar noutra app) recomeça logo. */
export function AtualizarSozinha({ id }: { id: string }) {
  const router = useRouter();
  useEffect(() => {
    let ate = Date.now() + DURANTE;
    let ultima = Date.now();
    let ocupada = false;
    let fora = false;
    const perguntar = async () => {
      if (ocupada || document.visibilityState !== "visible" || Date.now() > ate || Date.now() - ultima < ESPACO) return;
      ocupada = true;
      ultima = Date.now();
      try {
        await perguntarPeloPagamento(id);
      } catch {
        // Sem rede: tenta-se outra vez a seguir.
      }
      ocupada = false;
      if (!fora) router.refresh();
    };
    const voltou = () => {
      if (document.visibilityState !== "visible") return;
      ate = Date.now() + DURANTE;
      void perguntar();
    };
    const t = setInterval(() => void perguntar(), DE_QUANTO_EM_QUANTO);
    document.addEventListener("visibilitychange", voltou);
    return () => {
      fora = true;
      clearInterval(t);
      document.removeEventListener("visibilitychange", voltou);
    };
  }, [router, id]);
  return null;
}
