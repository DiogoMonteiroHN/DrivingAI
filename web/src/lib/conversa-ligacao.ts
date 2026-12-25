// Conversa por voz no debrief: a máquina de estados, sem browser nem SDK (chegam em `Meios`), para
// se poder provar cada saída. Regras que aqui se cumprem:
// - o microfone pede-se antes da conversa (recusado, não gasta uma tentativa) e larga-se sempre;
// - uma conversa que o servidor abriu fecha-se sempre, também a que abre depois de desistir;
// - as falas mostram-se logo com o texto do SDK, e trocam-se pelas do servidor (texto certo).
import {
  AVISO_CONVERSA, type ConversaAberta, type ConversaRecusada, type ErroEcra, type EstadoConversa, type FalaConversa,
  type LinguaConversa, type ParticipanteConversa, type PedidoConversa,
} from "./conversa-tipos.ts";
import type { Decisao } from "./debrief.ts";
import type { IdEspecialista } from "./equipa-sessao.ts";

// ---- O que vem de fora --------------------------------------------------------------------

export type EventoVoz =
  /** O engenheiro (ou um especialista) está a falar, ou calou-se. */
  | { tipo: "som"; falando: boolean }
  /** Mudou a voz de quem fala. */
  | { tipo: "voz"; voz_id: string }
  | { tipo: "fala"; papel: "piloto" | "engenheiro"; texto: string }
  | { tipo: "interrompida" }
  /** O microfone deixou de funcionar (desligado, permissão retirada). */
  | { tipo: "microfone" }
  /** A rede falhou e a ligação está a tentar voltar (`ha: false`), ou voltou. */
  | { tipo: "rede"; ha: boolean }
  /** A ligação acabou: o outro lado saiu, ou caiu a rede. */
  | { tipo: "fim"; motivo: "saiu" | "caiu" };

export type LigacaoVoz = {
  silenciar(mudo: boolean): void;
  escrever(texto: string): void;
  /** O piloto está a escrever: não é silêncio. */
  aEscrever(): void;
  /** Desliga e larga o microfone. */
  fechar(): void;
};
export type AdaptadorVoz = (p: { token: string; sinal: AbortSignal; aoEvento: (e: EventoVoz) => void }) => Promise<LigacaoVoz>;

export type Meios = {
  lingua: LinguaConversa;
  /** O adaptador (carrega o SDK só agora). */
  voz(): Promise<AdaptadorVoz>;
  /** Pede o microfone; devolve como o largar. Falha se o piloto recusar. */
  microfone(): Promise<() => void>;
  /** Nunca falha: sem resposta, é o erro "rede". */
  pedir(p: PedidoConversa): Promise<ConversaAberta | ConversaRecusada | { ok: true } | { ok: false; erro: "rede" }>;
  ler(chamada: string): Promise<EstadoConversa | null>;
  agora(): number;
  /** Chama `f` daqui a `ms`; devolve como cancelar. */
  daqui(ms: number, f: () => void): () => void;
  /** Avisa os outros separadores de que esta conversa passou para aqui. */
  avisar(chamada: string): void;
};

// ---- O que o ecrã vê ----------------------------------------------------------------------

export type Fase = "parada" | "a_abrir" | "aberta" | "caiu" | "a_acabar" | "acabada";
export type EstadoLigacao = {
  fase: Fase;
  /** A abrir há mais tempo do que o normal. */
  demora: boolean;
  vez: "ouvir" | "pensar" | "falar";
  /** De quem foi a última voz: null = o engenheiro. Está a falar se `vez` = "falar". */
  quem: IdEspecialista | null;
  participantes: IdEspecialista[];
  silenciado: boolean;
  /** A meio da conversa, sem rede: ninguém ouve o piloto enquanto não voltar. */
  semRede: boolean;
  /** Acabou aqui, mas o servidor ainda não o confirmou: as falas só estão neste ecrã. */
  porGuardar: boolean;
  /** O que o piloto disse no fim ainda não está guardado: só aparece na transcrição, que chega depois. */
  aConfirmar: boolean;
  /** O que o piloto disse no fim e que se sabe que não ficou guardado. */
  perdida: string | null;
  falas: FalaConversa[];
  decisoes: Decisao[];
  /** Segundos que faltam, só no último minuto. */
  resta_s: number | null;
  erro: ErroEcra | "noutro_separador" | null;
  /** Uma conversa que ficou aberta: continuar essa ou terminá-la. */
  outra: string | null;
};
export const PARADA: EstadoLigacao = {
  fase: "parada", demora: false, vez: "ouvir", quem: null, participantes: [], silenciado: false, semRede: false, porGuardar: false,
  aConfirmar: false, perdida: null, falas: [], decisoes: [], resta_s: null, erro: null, outra: null,
};

export type Conversa = {
  estado(): EstadoLigacao;
  aoMudar(f: () => void): () => void;
  /** Começa uma conversa nova; com `outra`, termina primeiro essa. */
  ligar(outra?: string): void;
  /** Volta à conversa que caiu ou, com o id, à que ficou aberta. */
  religar(chamada?: string): void;
  terminar(): void;
  silenciar(mudo: boolean): void;
  /** false: não há conversa aberta, não há rede ou não há nada para dizer. */
  escrever(texto: string): boolean;
  aEscrever(): void;
  /** Saída da página: fecha tudo já, sem esperar por nada. */
  largar(): void;
  /** Outro separador ficou com esta conversa: larga-a sem a fechar. */
  tomada(chamada: string): void;
};

export const TEMPOS = {
  demora: 15_000, desiste: 32_000, ultimoMinuto: 60, leitura: 10_000, confirmar: 1_500, velha: 3_000,
  calou: 600, pensar: 15_000, despedida: 12_000, minimoReligar: 15, semRede: 15_000, fechar: 10_000,
  /** Depois de acabar, quando voltar a ver se a última fala ficou guardada: chega para duas rondas do servidor. */
  confirmada: [2, 3, 5, 10, 20, 30, 60, 60, 60, 60, 60, 60, 60, 60, 60, 60].map((s) => s * 1000),
} as const;
const COM_LETRAS = /[\p{L}\p{N}]/u;
const MAX_FALA = 1000;
const viva = (e: EstadoConversa) => e.estado === "a_tocar" || e.estado === "aberta";
/** Já se leu a transcrição: o que não ficou guardado já não fica. */
const acertada = (e: EstadoConversa) => e.estado === "liquidada" || e.estado === "sem_efeito";

// ---- As falas -----------------------------------------------------------------------------

/** O texto do SDK pode trazer as etiquetas das vozes (<Pneus>…</Pneus>): cada pedaço é de quem o
 *  diz. A etiqueta é o id do especialista com maiúscula, igual em todas as línguas. */
export function pedacos(texto: string, participantes: readonly IdEspecialista[]): { especialista: IdEspecialista | null; texto: string }[] {
  const out: { especialista: IdEspecialista | null; texto: string }[] = [];
  const juntar = (especialista: IdEspecialista | null, bruto: string) => {
    const t = bruto.replace(/<\/?[A-Za-z]+>/g, " ").replace(/\s+/g, " ").trim();
    if (!COM_LETRAS.test(t)) return;
    const ultimo = out.at(-1);
    if (ultimo && ultimo.especialista === especialista) ultimo.texto += ` ${t}`;
    else out.push({ especialista, texto: t });
  };
  let i = 0;
  for (const m of texto.matchAll(/<([A-Z][a-z]+)>([\s\S]*?)<\/\1>/g)) {
    juntar(null, texto.slice(i, m.index));
    juntar(participantes.find((p) => p === m[1].toLowerCase()) ?? null, m[2]);
    i = m.index + m[0].length;
  }
  juntar(null, texto.slice(i));
  return out;
}

/** Uma fala do SDK ainda por confirmar pelo servidor. */
export type Imediata = FalaConversa & { em: number };

/** O que o servidor traz de novo: quantas falas do piloto, e se já responde à última. */
export function novidades(antes: FalaConversa[], agora: FalaConversa[]): { doPiloto: number; respondeu: boolean } {
  let i = 0;
  while (i < antes.length && i < agora.length && antes[i].papel === agora[i].papel && antes[i].texto === agora[i].texto) i++;
  return {
    doPiloto: agora.slice(i).filter((f) => f.papel === "piloto").length,
    respondeu: i < agora.length && agora.at(-1)?.papel === "engenheiro",
  };
}

/** As que continuam por confirmar depois de o servidor responder. Os textos não batem certo (o SDK
 *  dá os números por extenso, o servidor com algarismos): conta-se o que chegou de novo. Com uma
 *  fala do piloto confirmada, está confirmado tudo o que se disse antes dela. Passados uns segundos
 *  vale sempre o do servidor, mesmo que não tenha lá essa fala. */
export function porConfirmar(antes: FalaConversa[], agora: FalaConversa[], imediatas: Imediata[], pedidoEm: number): Imediata[] {
  const { doPiloto, respondeu } = novidades(antes, agora);
  const pilotos = imediatas.flatMap((f, i) => (f.papel === "piloto" ? [i] : []));
  const confirmadas = respondeu ? pilotos[doPiloto] ?? imediatas.length : (pilotos[Math.min(doPiloto, pilotos.length) - 1] ?? -1) + 1;
  return imediatas.filter((f, i) => i >= confirmadas && pedidoEm - f.em <= TEMPOS.velha);
}

/** O que o piloto disse no fim e que não ficou no servidor. Vai pela ordem, e cada fala guardada conta
 *  para uma só: um "sim" no fim não é o "sim" de outra que já lá está. */
export function porResponder(noEcra: FalaConversa[], guardadas: FalaConversa[]): string | null {
  const doPiloto = (fs: FalaConversa[]) => fs.filter((f) => f.papel === "piloto" && COM_LETRAS.test(f.texto)).map((f) => f.texto);
  /** Só as palavras, com um espaço antes de cada uma. */
  const limpa = (t: string) => ` ${t.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim()}`;
  const ditas = doPiloto(noEcra);
  const palavras = ditas.map(limpa);
  /** Quantas de `ditas` já lá estão. */
  let i = 0;
  for (const g of doPiloto(guardadas).map(limpa)) {
    /** Até onde vão as primeiras que, sozinhas ou juntas com as seguintes, servem (0 = nenhuma). */
    const ate = (serve: (t: string) => boolean) => {
      for (let de = i; de < ditas.length; de++)
        for (let fim = de, t = ""; fim < ditas.length && t.length <= g.length; fim++) if (serve((t += palavras[fim]))) return fim + 1;
      return 0;
    };
    // As mesmas palavras. Se não houver, o fim delas: a guardada pode trazer mais alguma coisa antes, e
    // de uma muito comprida só ficou o fim.
    i = ate((t) => t === g) || ate((t) => g.endsWith(t) || (t.length > 200 && g.endsWith(t.slice(-200)))) || i;
  }
  return ditas.slice(i).join(" ") || null;
}

// ---- A máquina ----------------------------------------------------------------------------

/** Uma ligação, da abertura ao fim. Tudo o que é dela (temporizadores, microfone, SDK) larga-se junto. */
type Ligacao = {
  ctrl: AbortController;
  relogios: Map<string, () => void>;
  largarMic: () => void;
  voz: LigacaoVoz | null;
  fimEm: number;
  /** Está a voltar a uma conversa que ficou aberta (daqui ou de outro separador): cancelar não a termina. */
  deFora: string | null;
  /** A conversa já acabou no servidor: falta só acabar de ouvir a despedida. */
  aDespedir: boolean;
};
const nada = () => {};

export function criarConversa(m: Meios): Conversa {
  let e = PARADA;
  const ouvintes = new Set<() => void>();
  let atual: Ligacao | null = null;
  /** A conversa que o servidor abriu e que ainda não sabemos fechada. */
  let chamada: string | null = null;
  let participantes: ParticipanteConversa[] = [];
  let servidor: FalaConversa[] = [];
  let imediatas: Imediata[] = [];
  /** O servidor já mostrou uma resposta que o SDK ainda não anunciou: não se mostra outra vez. */
  let aFrente = false;
  let lidoEm = 0;
  /** A última fala do piloto, se a conversa acabou e o servidor não a tem. */
  let falta: string | null = null;
  /** A conversa acabada em que ainda se espera por ela. */
  let aEspera: string | null = null;

  function mudar(p: Partial<EstadoLigacao>) {
    e = { ...e, ...p };
    for (const f of [...ouvintes]) f();
  }
  const doPiloto = (texto: string): FalaConversa => ({ papel: "piloto", especialista: null, texto });
  const falas = () => [...servidor, ...imediatas.map(({ papel, especialista, texto }) => ({ papel, especialista, texto }))];

  /** Um temporizador por nome: marcar outra vez substitui. */
  function marcar(l: Ligacao, nome: string, ms: number, f: () => void) {
    l.relogios.get(nome)?.();
    l.relogios.set(nome, m.daqui(ms, () => {
      l.relogios.delete(nome);
      if (l === atual) f();
    }));
  }
  function desmarcar(l: Ligacao, nome: string) {
    l.relogios.get(nome)?.();
    l.relogios.delete(nome);
  }

  /** Larga o microfone, o som e os temporizadores. Não mexe na conversa do servidor. */
  function soltar() {
    const l = atual;
    atual = null;
    if (!l) return;
    for (const cancelar of l.relogios.values()) cancelar();
    l.relogios.clear();
    l.largarMic();
    l.ctrl.abort();
    l.voz?.fechar();
  }
  const fechar = (id: string) => m.pedir({ acao: "fechar", chamada: id });

  async function abrir(id: string | null, outra?: string) {
    if (e.fase !== "parada" && e.fase !== "caiu") return;
    const volta = e.fase;
    const l: Ligacao = { ctrl: new AbortController(), relogios: new Map(), largarMic: nada, voz: null, fimEm: 0, deFora: volta === "parada" ? id : null, aDespedir: false };
    atual = l;
    if (id) chamada = id;
    mudar({ fase: "a_abrir", demora: false, erro: null, silenciado: false, semRede: false, quem: null, resta_s: null, outra: null });
    /** Não abriu: volta ao que estava, com a frase do erro. */
    const falhou = (erro: ErroEcra, porTerminar: string | null = null) => {
      if (l !== atual) return;
      soltar();
      if (volta === "parada") chamada = null;
      mudar({ fase: volta, erro, outra: porTerminar });
    };

    const adaptador = m.voz();
    adaptador.catch(nada);
    let largar: () => void;
    try {
      largar = await m.microfone();
    } catch {
      return falhou("microfone", l.deFora);
    }
    if (l !== atual) return largar();
    l.largarMic = largar;

    marcar(l, "demora", TEMPOS.demora, () => mudar({ demora: true }));
    marcar(l, "desiste", TEMPOS.desiste, () => {
      if (!id && chamada) void fechar(chamada);
      falhou("rede", l.deFora);
    });
    if (outra) await fechar(outra);
    if (l !== atual) return;
    const r = await m.pedir(id ? { acao: "religar", chamada: id } : { acao: "ligar", lingua: m.lingua, aviso: AVISO_CONVERSA });
    if (l !== atual) {
      // Desistiu-se entretanto: a conversa que abriu tarde fecha-se logo.
      if (!id && "chamada" in r && r.ok) void fechar(r.chamada);
      return;
    }
    if (!r.ok) {
      if (id && r.erro === "terminada") {
        soltar();
        return acabar(null);
      }
      const porTerminar = r.erro === "em_curso" ? ("chamada" in r && r.chamada) || null : r.erro === "rede" || r.erro === "falhou" ? l.deFora : null;
      return falhou(r.erro, porTerminar);
    }
    if (!("chamada" in r)) return falhou("falhou");
    chamada = r.chamada;
    participantes = r.participantes;
    mudar({ participantes: r.participantes.map((p) => p.especialista) });
    let voz: LigacaoVoz;
    try {
      voz = await (await adaptador)({ token: r.token, sinal: l.ctrl.signal, aoEvento: (ev) => (l === atual ? receber(l, ev) : undefined) });
    } catch {
      if (l !== atual) return;
      if (!id) void fechar(r.chamada);
      return falhou("rede", l.deFora);
    }
    if (l !== atual) return voz.fechar();
    l.voz = voz;
    // O SDK já tem o seu microfone: larga-se o que serviu para pedir a autorização.
    l.largarMic();
    l.largarMic = nada;
    desmarcar(l, "demora");
    desmarcar(l, "desiste");
    m.avisar(r.chamada);
    mudar({ fase: "aberta", demora: false });
    pensar(l);
    acertarTempo(l, r.max_s);
    marcar(l, "leitura", TEMPOS.confirmar, () => void ler(l));
  }

  function acertarTempo(l: Ligacao, resta_s: number) {
    l.fimEm = m.agora() + resta_s * 1000;
    const falta = resta_s - TEMPOS.ultimoMinuto;
    if (falta > 0) {
      if (e.resta_s !== null) mudar({ resta_s: null });
      marcar(l, "tempo", falta * 1000, () => contar(l));
    } else contar(l);
  }
  function contar(l: Ligacao) {
    const resta_s = Math.max(0, Math.round((l.fimEm - m.agora()) / 1000));
    if (resta_s !== e.resta_s) mudar({ resta_s });
    // Passado o tempo, o servidor despede-se; se nada acontecer, acaba-se daqui.
    if (resta_s > 0) marcar(l, "tempo", 1000, () => contar(l));
    else marcar(l, "tempo", TEMPOS.despedida * 2, () => terminar());
  }

  /** Lê a conversa do servidor: o texto certo, as decisões, o tempo e se já acabou. */
  async function ler(l: Ligacao) {
    const id = chamada;
    if (!id) return;
    const pedidoEm = m.agora();
    const s = await m.ler(id);
    if (l !== atual) return;
    // Uma resposta atrasada não apaga o que uma mais nova já trouxe.
    if (s && pedidoEm >= lidoEm) {
      guardar(s, pedidoEm);
      if (viva(s)) {
        if (s.estado === "aberta") acertarTempo(l, s.resta_s);
      } else if (!l.aDespedir) {
        // Acabou no servidor, mas a despedida ainda se está a ouvir: espera-se que o outro lado saia.
        l.aDespedir = true;
        mudar({ resta_s: null });
        marcar(l, "tempo", TEMPOS.despedida, () => terminar());
      }
    }
    if (!l.aDespedir) marcar(l, "leitura", imediatas.length ? TEMPOS.confirmar : TEMPOS.leitura, () => void ler(l));
  }
  function guardar(s: EstadoConversa, pedidoEm: number) {
    if (!viva(s)) falta = porResponder(falas(), s.falas) ?? (falta && porResponder([...servidor, doPiloto(falta)], s.falas));
    if (novidades(servidor, s.falas).respondeu) aFrente = !imediatas.some((f) => f.papel === "engenheiro");
    imediatas = porConfirmar(servidor, s.falas, imediatas, pedidoEm);
    servidor = s.falas;
    lidoEm = pedidoEm;
    // Depois de acabar, as decisões já estão no debrief e não vêm aqui: ficam as que se viram.
    mudar({ falas: falas(), aConfirmar: falta !== null && !acertada(s), perdida: acertada(s) ? falta : null, decisoes: s.decisoes.length ? s.decisoes : e.decisoes });
  }

  function juntar(l: Ligacao, papel: FalaConversa["papel"], partes: { especialista: IdEspecialista | null; texto: string }[]) {
    const em = m.agora();
    if (papel === "engenheiro" && aFrente) partes = [];
    aFrente = false;
    // O SDK pode repetir o que o piloto escreveu. Depois de uma resposta, já é ele a dizê-lo outra vez.
    const todas = falas();
    const vistas = papel === "piloto" ? todas.slice(todas.findLastIndex((x) => x.papel === "engenheiro") + 1) : imediatas;
    for (const p of partes) {
      if (vistas.some((x) => x.papel === papel && x.texto === p.texto)) continue;
      imediatas = [...imediatas, { papel, ...p, em }];
    }
    mudar({ falas: falas() });
    marcar(l, "leitura", papel === "piloto" ? 400 : 700, () => void ler(l));
  }
  function pensar(l: Ligacao) {
    if (e.vez !== "falar") mudar({ vez: "pensar" });
    marcar(l, "pensar", TEMPOS.pensar, () => e.vez === "pensar" && mudar({ vez: "ouvir" }));
  }

  function receber(l: Ligacao, ev: EventoVoz) {
    switch (ev.tipo) {
      case "som":
        if (ev.falando) {
          desmarcar(l, "calou");
          if (e.vez !== "falar") mudar({ vez: "falar" });
          // Entre duas vozes há um instante de silêncio: só passado um pouco é a vez do piloto.
        } else if (e.vez === "falar") marcar(l, "calou", TEMPOS.calou, () => mudar({ vez: "ouvir" }));
        return;
      case "voz":
        return mudar({ quem: participantes.find((p) => p.voz_id === ev.voz_id)?.especialista ?? null });
      case "fala": {
        const partes = ev.papel === "engenheiro"
          ? pedacos(ev.texto, participantes.map((p) => p.especialista))
          : [{ especialista: null, texto: ev.texto.trim() }].filter((p) => COM_LETRAS.test(p.texto));
        if (partes.length === 0) return;
        juntar(l, ev.papel, partes);
        if (ev.papel === "piloto") pensar(l);
        return;
      }
      case "interrompida":
        desmarcar(l, "calou");
        return mudar({ vez: "ouvir" });
      case "microfone":
        return terminar("microfone");
      case "rede":
        if (ev.ha !== e.semRede) return;
        // Voltou, ou então desiste-se: o piloto não fica a falar sozinho com o microfone aberto.
        if (ev.ha) desmarcar(l, "rede");
        else marcar(l, "rede", TEMPOS.semRede, () => void perdeu(l, "caiu"));
        return mudar({ semRede: !ev.ha });
      case "fim":
        return void perdeu(l, ev.motivo);
    }
  }

  /** A ligação acabou sem o piloto a fechar: foi o engenheiro que se despediu, ou caiu? */
  async function perdeu(l: Ligacao, motivo: "saiu" | "caiu") {
    const { aDespedir } = l;
    soltar();
    if (aDespedir) return acabar(null);
    mudar({ fase: motivo === "caiu" ? "caiu" : "a_acabar", resta_s: null, quem: null, vez: "ouvir" });
    const id = chamada;
    const pedidoEm = m.agora();
    const s = id ? await m.ler(id) : null;
    // Entretanto o piloto já escolheu (continuar ou terminar).
    if (atual || chamada !== id || (e.fase !== "caiu" && e.fase !== "a_acabar")) return;
    if (s) guardar(s, pedidoEm);
    if (s && (!viva(s) || s.resta_s < TEMPOS.minimoReligar)) return acabar(null);
    mudar({ fase: "caiu" });
  }

  function terminar(erro: ErroEcra | null = null) {
    if (e.fase !== "a_abrir" && e.fase !== "aberta" && e.fase !== "caiu") return;
    const abrindo = e.fase === "a_abrir";
    const deFora = atual?.deFora ?? null;
    soltar();
    // Cancelar antes de a conversa começar: não há nada para guardar.
    if (abrindo && falas().length === 0) {
      if (chamada && !deFora) void fechar(chamada);
      chamada = null;
      return mudar({ fase: "parada", demora: false, erro, outra: deFora });
    }
    void acabar(erro);
  }

  /** Fecha no servidor e fica com o texto certo. Se ele não o confirmar (sem rede), a conversa acaba
   *  na mesma aqui, com as falas no ecrã, e continua a tentar-se. */
  async function acabar(erro: ErroEcra | null) {
    const id = chamada;
    mudar({ fase: "a_acabar", erro, resta_s: null, quem: null, vez: "ouvir", demora: false });
    for (let i = 0; id; i++) {
      if (i) await new Promise<void>((r) => m.daqui([1000, 3000][i - 1] ?? TEMPOS.fechar, r));
      if (chamada !== id) return;
      const f = await fechar(id);
      const s = f.ok || f.erro !== "rede" ? await m.ler(id) : null;
      if (chamada !== id) return;
      if (s) guardar(s, m.agora());
      // Já sem a sessão iniciada não vale a pena insistir: o servidor fecha-a sozinho.
      if ((s && !viva(s)) || (!f.ok && f.erro === "sessao")) break;
      mudar({ fase: "acabada", porGuardar: true });
    }
    chamada = null;
    imediatas = falta && e.aConfirmar ? [{ ...doPiloto(falta), em: Infinity }] : [];
    mudar({ fase: "acabada", porGuardar: false, falas: falas() });
    if (id && e.aConfirmar) void confirmar(id);
  }
  /** A última fala do piloto continua no ecrã até se saber se ficou guardada. */
  async function confirmar(id: string) {
    aEspera = id;
    for (const ms of TEMPOS.confirmada) {
      await new Promise<void>((r) => m.daqui(ms, r));
      if (aEspera !== id) return;
      const s = await m.ler(id);
      if (aEspera !== id) return;
      if (s) guardar(s, m.agora());
      if (!e.aConfirmar) break;
    }
    aEspera = null;
    if (e.aConfirmar) return;
    imediatas = [];
    mudar({ falas: falas() });
  }

  return {
    estado: () => e,
    aoMudar(f) {
      ouvintes.add(f);
      return () => ouvintes.delete(f);
    },
    ligar: (outra) => void abrir(null, outra),
    religar(id) {
      const alvo = id ?? chamada;
      if (alvo) void abrir(alvo);
    },
    terminar: () => terminar(),
    silenciar(mudo) {
      if (e.fase !== "aberta") return;
      atual?.voz?.silenciar(mudo);
      mudar({ silenciado: mudo });
    },
    escrever(texto) {
      const t = texto.trim().slice(0, MAX_FALA);
      const l = atual;
      if (e.fase !== "aberta" || e.semRede || !l?.voz || !COM_LETRAS.test(t)) return false;
      l.voz.escrever(t);
      juntar(l, "piloto", [{ especialista: null, texto: t }]);
      pensar(l);
      return true;
    },
    aEscrever: () => atual?.voz?.aEscrever(),
    largar() {
      const id = chamada;
      soltar();
      chamada = null;
      aEspera = null;
      if (id) void fechar(id);
      if (e.fase !== "parada" && (e.fase !== "acabada" || e.porGuardar)) mudar({ fase: "acabada", porGuardar: false, resta_s: null, demora: false });
    },
    tomada(id) {
      if (id !== chamada || e.fase === "a_acabar") return;
      soltar();
      chamada = null;
      mudar({ fase: "acabada", porGuardar: false, erro: "noutro_separador", resta_s: null, quem: null });
    },
  };
}
