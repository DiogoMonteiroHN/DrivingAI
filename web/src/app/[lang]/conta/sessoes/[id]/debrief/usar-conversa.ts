"use client";

import { useRouter } from "next/navigation";
import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { documentoDaConversa, PARAMETRO_FALAR } from "@/lib/conversa-pagina";
import { pedidos } from "@/lib/conversa-pedidos";
import type { DisponibilidadeConversa } from "@/lib/conversa-tipos";
import type { NesteSeparador, Painel } from "./conversa";

const semSubscricao = () => () => {};

/** A conversa por voz, vista pelo cartão do debrief. Na página normal só pergunta se se pode falar
 *  (para mostrar o botão); o ecrã da conversa, a máquina de estados e a voz carregam-se na página
 *  aberta para falar (?falar=1), que é a única com a CSP para isso. */
export function useConversa({ lang, sessao, falar, ativa }: { lang: string; sessao: string; falar: boolean; ativa: boolean }) {
  const router = useRouter();
  const rota = `/${lang}/conta/sessoes/${sessao}/debrief/conversa`;
  const [disponivel, setDisponivel] = useState<DisponibilidadeConversa | null>(null);
  const [aPreparar, setAPreparar] = useState(falar && ativa);
  /** Carregou em falar e afinal não pode (chegou ao limite, por exemplo). */
  const [recusada, setRecusada] = useState(false);
  const [aberta, setAberta] = useState<(NesteSeparador & { Painel: typeof Painel }) | null>(null);
  const estado = useSyncExternalStore(aberta?.conversa.aoMudar ?? semSubscricao, () => aberta?.conversa.estado() ?? null, () => null);
  const guardada = estado?.fase === "acabada" && !estado.porGuardar;
  const aConfirmar = estado?.aConfirmar ?? false;
  /** O endereço deixa de pedir a conversa (recarregar a página não volta a abri-la) e a página volta a
   *  ler o debrief. Pelo router, sem saltar para o topo: com o history, o Next saltava. Sem rede fica
   *  para depois: o router trocava a página pela de erro do browser. */
  const limparEndereco = useCallback(() => {
    if (!navigator.onLine) return;
    if (location.search) router.replace(location.pathname, { scroll: false });
    else router.refresh();
  }, [router]);

  useEffect(() => {
    if (!ativa) return;
    const ctrl = new AbortController();
    let largar = () => {};
    void (async () => {
      const d = await pedidos(rota).disponibilidade(ctrl.signal);
      if (ctrl.signal.aborted) return;
      setDisponivel(d);
      const quer = new URLSearchParams(location.search).get(PARAMETRO_FALAR) === "1";
      if (quer && (d?.disponivel || d?.motivo === "em_curso")) {
        // Chegou aqui por dentro do site: este documento não pode ligar à voz. Carrega-se de novo.
        if (!documentoDaConversa()) return location.reload();
        const m = await import("./conversa").catch(() => null);
        if (ctrl.signal.aborted) return;
        if (m) {
          const c = m.criar(lang, rota);
          largar = c.largar;
          setAberta({ ...c, Painel: m.Painel });
        } else limparEndereco();
      } else if (quer && d) {
        limparEndereco();
        setRecusada(true);
      }
      setAPreparar(false);
    })();
    return () => {
      ctrl.abort();
      largar();
    };
  }, [ativa, lang, rota, limparEndereco]);

  useEffect(() => {
    if (!guardada) return;
    // O que se disse e combinou já está no debrief: vem de lá, com os botões de ouvir. E outra vez
    // quando se souber da última fala do piloto, que pode chegar mais tarde.
    limparEndereco();
    // Pode ter chegado ao limite: o botão não fica a prometer outra.
    const ctrl = new AbortController();
    void pedidos(rota).disponibilidade(ctrl.signal).then((d) => d && setDisponivel(d));
    return () => ctrl.abort();
  }, [guardada, aConfirmar, rota, limparEndereco]);

  const preferirEscrever = useCallback(() => {
    aberta?.conversa.largar();
    setAberta(null);
    limparEndereco();
  }, [aberta, limparEndereco]);

  return { disponivel, aPreparar, recusada, aberta, estado, preferirEscrever };
}
