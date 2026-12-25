// SÓ PARA OS TESTES (web/e2e): uma conversa a fingir, sem rede, comandada pelo teste através de
// window.lapsmateConversa. Nunca chega à produção: este ficheiro só entra no site compilado com
// CONVERSA_SIMULADA=1, o next.config.ts recusa isso na Vercel, e aqui só funciona em localhost.
import type { AdaptadorVoz, EventoVoz } from "./conversa-ligacao.ts";

export type Simulada = {
  /** O teste diz o que acontece ("som", "voz", "fala", "interrompida", "microfone", "rede", "fim"). */
  emitir(e: EventoVoz): void;
  escritas: string[];
  mudo: boolean;
  /** A ligação já foi fechada pelo ecrã? */
  fechada: boolean;
  /** O bilhete recebido (sintético). */
  token: string;
};
type Janela = { lapsmateConversa?: Simulada; lapsmateConversaAbre?: Promise<void> };

export const ligarSimulada: AdaptadorVoz = async ({ token, sinal, aoEvento }) => {
  if (!["localhost", "127.0.0.1"].includes(location.hostname)) throw new Error("a conversa a fingir é só para testes locais");
  const janela = window as unknown as Janela;
  // O teste pode segurar a abertura (demora, desistir a meio).
  await janela.lapsmateConversaAbre;
  if (sinal.aborted) throw new Error("cancelada");
  const s: Simulada = { emitir: (e) => (s.fechada ? undefined : aoEvento(e)), escritas: [], mudo: false, fechada: false, token };
  janela.lapsmateConversa = s;
  return {
    silenciar: (m) => void (s.mudo = m),
    escrever: (t) => void s.escritas.push(t),
    aEscrever: () => {},
    fechar: () => void (s.fechada = true),
  };
};
