"use client";

import { useRouter } from "next/navigation";
import { useEffect } from "react";

const DE_QUANTO_EM_QUANTO = 15_000;
const DURANTE = 20 * 60_000;

/** Com um pagamento à espera, volta a ler a página sozinha (só com ela à vista, até 20 min):
 *  o plano aparece ativo sem o piloto ter de carregar em nada. */
export function AtualizarSozinha() {
  const router = useRouter();
  useEffect(() => {
    const inicio = Date.now();
    const t = setInterval(() => {
      if (Date.now() - inicio > DURANTE) clearInterval(t);
      else if (document.visibilityState === "visible") router.refresh();
    }, DE_QUANTO_EM_QUANTO);
    return () => clearInterval(t);
  }, [router]);
  return null;
}
