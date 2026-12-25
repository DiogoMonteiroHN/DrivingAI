// Conversa por voz no debrief: a ligação a sério, com o SDK da ElevenLabs (versão fixa) por
// WebRTC e um bilhete de uso único. Só se carrega ao carregar em "Começar a falar". Nada do que
// se diz vai para a consola nem para registos.
//
// Três coisas que o SDK 1.45.0 não faz sozinho, e que aqui se fazem:
// - desistir a meio da abertura (ficaria com o microfone aberto até 30 s à espera do outro lado);
// - avisar que o microfone deixou de funcionar;
// - avisar que a rede falhou (ele cala-se enquanto tenta voltar, e pode tentar mais de 3 minutos).
// Usam o interior do pacote: por isso a versão é exata e há um teste que confirma a forma.
import { Conversation, WebRTCConnection } from "@elevenlabs/client";
import type { AdaptadorVoz, EventoVoz } from "./conversa-ligacao.ts";

/** Servido por nós (igual ao do pacote; ver csp.test.ts): a CSP não deixa correr código de blob:. */
const WORKLET = "/vendor/elevenlabs/rawAudioProcessor.js";
/** Mensagem que faz o engenheiro falar primeiro. Só pontuação: o servidor não a conta como fala. */
const ARRANQUE = "…";
const VER_MS = 1000;

/** O SDK só entrega a ligação depois de aberta. Aqui apanha-se ao nascer, pelo objeto dos worklets
 *  (um por tentativa), para se poder fechar antes disso. */
const aoNascer = new WeakMap<object, (l: WebRTCConnection) => void>();
const escutar = WebRTCConnection.prototype["setupRoomEventListeners"];
WebRTCConnection.prototype["setupRoomEventListeners"] = function (this: WebRTCConnection) {
  escutar.call(this);
  const caminhos = this["workletPaths"];
  if (caminhos) aoNascer.get(caminhos)?.(this);
};

function largarMicrofone(l: WebRTCConnection) {
  l.getRoom().localParticipant.audioTrackPublications.forEach((p) => p.track?.stop());
}

type Canal = { getConnectionState(): string };
/** Ainda vai e vem som? O livekit só o dá por perdido uns 16 s depois; o browser vê antes, aos 6 ou
 *  7 s, que ninguém responde do outro lado. */
export function haRede(sala: { state: string; engine: { pcManager?: { publisher: Canal; subscriber?: Canal } } }): boolean {
  const { publisher, subscriber } = sala.engine.pcManager ?? {};
  return sala.state === "connected" && ![publisher, subscriber].some((c) => ["disconnected", "failed"].includes(c?.getConnectionState() ?? ""));
}

export const ligarElevenLabs: AdaptadorVoz = async ({ token, sinal, aoEvento }) => {
  const workletPaths = { rawAudioProcessor: WORKLET };
  let ligacao: WebRTCConnection | null = null;
  let vigia: ReturnType<typeof setInterval> | undefined;
  let acabou = false;
  const emitir = (e: EventoVoz) => {
    if (!acabou) aoEvento(e);
  };
  const desistir = () => {
    if (!ligacao) return;
    largarMicrofone(ligacao);
    // Faz falhar a abertura do SDK, que se arruma sozinho.
    void ligacao.getRoom().disconnect();
  };
  aoNascer.set(workletPaths, (l) => {
    ligacao = l;
    // Desistiu-se ainda antes de haver ligação: nem se chega a ligar.
    if (sinal.aborted) throw new Error("cancelada");
  });
  sinal.addEventListener("abort", desistir, { once: true });
  /** Também quando a ligação cai sozinha: aí o SDK não larga o som nem o microfone. */
  const arrumar = () => {
    clearInterval(vigia);
    if (!ligacao) return;
    largarMicrofone(ligacao);
    ligacao["releaseAudioResources"]();
  };

  let conversa: Awaited<ReturnType<typeof Conversation.startSession>>;
  try {
    conversa = await Conversation.startSession({
      conversationToken: token,
      connectionType: "webrtc",
      workletPaths,
      onModeChange: ({ mode }) => emitir({ tipo: "som", falando: mode === "speaking" }),
      onAgentSpeakerChange: (voz_id) => emitir({ tipo: "voz", voz_id }),
      onMessage: ({ role, message }) => emitir({ tipo: "fala", papel: role === "user" ? "piloto" : "engenheiro", texto: message }),
      onInterruption: () => emitir({ tipo: "interrompida" }),
      onDisconnect: ({ reason }) => {
        arrumar();
        emitir({ tipo: "fim", motivo: reason === "error" ? "caiu" : "saiu" });
        acabou = true;
      },
    });
  } finally {
    sinal.removeEventListener("abort", desistir);
  }

  const fechar = () => {
    acabou = true;
    arrumar();
    void conversa.endSession().catch(() => {});
  };
  if (sinal.aborted) {
    fechar();
    throw new Error("cancelada");
  }

  let mudo = false;
  let semMic = 0;
  let comRede = true;
  if (!acabou) vigia = setInterval(() => {
    if (!ligacao) return;
    const ha = haRede(ligacao.getRoom());
    if (ha !== comRede) emitir({ tipo: "rede", ha });
    comRede = ha;
    // O livekit volta a pedir o microfone quando ele cai: só à segunda vez sem som é que se perdeu.
    if (mudo || !ha) return void (semMic = 0);
    let vivo = false;
    ligacao.getRoom().localParticipant.audioTrackPublications.forEach((p) => {
      if (p.track?.mediaStreamTrack.readyState === "live") vivo = true;
    });
    semMic = vivo ? 0 : semMic + 1;
    if (semMic === 2) emitir({ tipo: "microfone" });
  }, VER_MS);
  conversa.sendUserMessage(ARRANQUE);
  return {
    silenciar(m) {
      mudo = m;
      conversa.setMicMuted(m);
    },
    escrever: (texto) => conversa.sendUserMessage(texto),
    aEscrever: () => conversa.sendUserActivity(),
    fechar,
  };
};
