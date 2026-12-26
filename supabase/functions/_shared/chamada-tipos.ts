// Conversa por voz do debrief ("chamada" no código): os tipos do contrato de docs/CHAMADA.md.
// Só tipos, limites e nomes partilhados pelas funções `chamada`, `chamada-modelo` e
// `chamada-fim`. Sem rede nem lógica. Mudar aqui é mudar o contrato: mudar também o documento.

// ---- Línguas, especialistas e vozes ----------------------------------------------------

export const LINGUAS = ["pt-PT", "pt-BR", "es-ES", "en-GB"] as const;
export type Lingua = (typeof LINGUAS)[number];

/** Os mesmos ids do site (web/src/lib/equipa-sessao.ts). */
export const ESPECIALISTAS = [
  "performance", "spotter", "diretor", "pneus", "energia", "estratega", "meteorologia", "setup", "sistemas",
] as const;
export type IdEspecialista = (typeof ESPECIALISTAS)[number];

/** Três vozes para os nove especialistas; numa chamada entra no máximo um por voz. */
export const GRUPO_VOZ = {
  performance: "voz1", setup: "voz1", sistemas: "voz1",
  pneus: "voz2", energia: "voz2",
  estratega: "voz3", diretor: "voz3", spotter: "voz3", meteorologia: "voz3",
} as const satisfies Record<IdEspecialista, string>;
export type GrupoVoz = (typeof GRUPO_VOZ)[IdEspecialista];

/** A etiqueta de voz (<Pneus>…</Pneus>), igual em todas as línguas e sensível a maiúsculas: é a
 *  que o modelo escreve, a que vai para a ElevenLabs e o `label` das vozes do agente. */
export const ETIQUETA = {
  performance: "Performance", setup: "Setup", sistemas: "Sistemas",
  pneus: "Pneus", energia: "Energia",
  estratega: "Estratega", diretor: "Diretor", spotter: "Spotter", meteorologia: "Meteorologia",
} as const satisfies Record<IdEspecialista, string>;

/** voice_id da ElevenLabs por papel (chamada_config.vozes, por língua). */
export type Vozes = { engenheiro: string } & Record<GrupoVoz, string>;

// ---- Limites (os da base de dados são os mesmos) ---------------------------------------

export const LIMITES = {
  corpoChamada: 64 * 1024,
  corpoModelo: 128 * 1024,
  corpoFim: 1024 * 1024,
  valores: 250,
  valorTexto: 160,
  notas: 12_000,
  abertura: 600,
  participantes: 3,
  falaPiloto: 1000,
  /** O que se aceita da IA numa resposta (a base aceita um pouco mais: aviso do minuto, abertura). */
  frasesPorResposta: 8,
  /** De seguida, na voz de um especialista; a partir daí fala o engenheiro. */
  frasesSeguidas: 3,
  caracteresPorResposta: 600,
  tokensPorResposta: 300,
  decisoesPorResposta: 3,
  decisaoTexto: 300,
} as const;

/** O nome de um valor: [[ref]] no que o modelo escreve. */
export const REF = /^[a-z0-9_]{1,40}$/;
export const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
export const ID_CONVERSA = /^[A-Za-z0-9_-]{8,80}$/;
/** Cabeçalhos que o agente envia a `chamada-modelo` (além do Authorization). */
export const CABECALHO_CONVERSA = "x-lapsmate-conversa";
export const CABECALHO_LINGUA = "x-lapsmate-lingua";
/** Dita pela ElevenLabs quando a resposta tarda. Só as línguas com agente. Vem no princípio do que ela conta que o
 *  piloto ouviu dessa resposta, e não é nossa: tira-se antes de comparar (`semEspera`). */
export const ESPERA = { "pt-PT": "Deixa-me ver." } as const satisfies Partial<Record<Lingua, string>>;
/** Conversa reservada do ensaio de texto do Super Admin: não toca na base de dados. */
export const CONVERSA_ENSAIO = "ensaio";

// ---- O que se diz ----------------------------------------------------------------------

/** Um valor medido, com o texto pronto na língua do piloto. O texto diz de que tipo é:
 *  - acaba em ".", "!" ou "?": um facto, uma frase inteira que se diz tal e qual, sozinha, e que traz
 *    SEMPRE o assunto ("Os médios gastam 2,1% por volta."), para a IA não o dar a outra coisa;
 *  - senão: um nome, para o meio de uma frase da IA ou para uma decisão ("curva 4").
 *  `especialista` = de quem é a área (null: do engenheiro e de todos). */
export type Valor = { ref: string; texto: string; especialista: IdEspecialista | null };

/** Uma frase dita: como o modelo a escreveu (com [[ref]], sem etiqueta), como fica no ecrã (com
 *  algarismos) e como vai para a voz (números por extenso). null = voz do engenheiro. */
export type Frase = { fonte: string; texto: string; falado: string; especialista: IdEspecialista | null };

export type TipoDecisao = "setup" | "treino" | "alvo" | "nota";
export type Decisao = { tipo: TipoDecisao; texto: string };

/** Tokens de uma resposta, como a API os devolve (usage). */
export type Uso = { entrada: number; escrita: number; leitura: number; saida: number };

// ---- Estados ---------------------------------------------------------------------------

export type EstadoChamada = "a_tocar" | "aberta" | "terminada" | "liquidada" | "sem_efeito";
export type EstadoConversa = "a_tocar" | "ativa" | "substituida" | "liquidada";

/** Porque acabou. Os que o servidor decide numa resposta: */
export type FimServidor = "despedida" | "prazo" | "respostas" | "interruptor" | "falhas" | "silencio";
/** …e os outros: botão do piloto, caiu sem despedida, nunca abriu, falha nossa antes do bilhete. */
export type MotivoFim = FimServidor | "piloto" | "caiu" | "sem_resposta" | "sem_creditos" | "falhou";

/** O que fica gravado em chamada_turnos.tipo. */
export type TipoTurno = "abertura" | "retomar" | "resposta" | "silencio" | "falha" | "fim";

// ---- Respostas das funções da base de dados --------------------------------------------

/** Recusas de pedir_chamada e retomar_chamada (valor devolvido, não exceção). */
export type Recusa =
  | "desligada" | "plano" | "idade" | "em_curso" | "tentativas" | "limite_piloto" | "teto" | "sem_dados" | "terminada";

/** pedir_chamada e retomar_chamada. `chamada` numa recusa: a que está por terminar (em_curso). */
export type PedidoAceite = {
  ok: true;
  chamada: string;
  lingua: Lingua;
  max_s: number;
  agente: string;
  vozes: Vozes;
  participantes: IdEspecialista[];
};
export type PedidoRecusado = { ok: false; erro: Recusa; chamada?: string };
export type ResultadoPedido = PedidoAceite | PedidoRecusado;

/** ligar_conversa. */
export type ResultadoLigar = { ok: true } | { ok: false; motivo: "desconhecida" | "terminada" | "tentativas" };

/** Um turno anterior, só com as frases que o piloto ouviu (nenhuma, se a resposta ainda está a acabar). */
export type TurnoAnterior = { tipo: TipoTurno; piloto: string | null; frases: Frase[]; decisoes: Decisao[] };

/** turno_chamada: o que `chamada-modelo` tem de dizer a este pedido. */
export type TurnoNovo = {
  acao: "abertura" | "retomar" | "responder" | "silencio" | "despedir";
  turno: number;
  ordem: number;
  /** Só em "despedir". */
  motivo: FimServidor | null;
  lingua: Lingua;
  resta_s: number;
  /** Falta 1 minuto ou menos e ainda não se avisou: juntar a frase do aviso. */
  avisar_fim: boolean;
  /** Falhas do modelo já ditas nesta chamada (a segunda despede-se). */
  falhas: number;
  /** Quantas vezes seguidas o piloto ficou calado, contando com esta (1, 2…). */
  silencios: number;
  participantes: IdEspecialista[];
  valores: Valor[];
  notas: string;
  abertura: string;
  historico: TurnoAnterior[];
};
export type ResultadoTurno =
  | TurnoNovo
  | { acao: "repetir"; frases: Frase[]; fim: FimServidor | null }
  | { acao: "esperar" }
  | { acao: "fim"; motivo: "desconhecida" | "substituida" | "terminada" };

/** guardar_turno. Os tokens contam sempre, também quando não se guarda. */
export type ResultadoGuardar =
  | { guardado: true }
  | { guardado: false; motivo: "repetido" | "substituido" | "terminada" | "desconhecido" };

/** terminar_chamada. */
export type ResultadoTerminar = { estado: EstadoChamada | "desconhecida" };

/** liquidar_conversa. `estado` é o da chamada depois do acerto. */
export type ResultadoLiquidar =
  | { ok: true; repetida: boolean; estado: EstadoChamada }
  | { ok: false; motivo: "desconhecida" };

/** chamadas_por_acertar: o que a ronda tem de perguntar ou apagar na ElevenLabs. */
export type PorAcertar = { conversa: string; acao: "ler" | "apagar"; idade_s: number; com_falas: boolean };

/** config_chamada_servidor. Os segredos vêm do Vault (null = por guardar) e nunca saem do servidor. */
export type ConfigServidor = {
  ligada: boolean;
  modelo: string;
  modelo_voz: string;
  max_segundos: number;
  creditos_reserva: number;
  agentes: Partial<Record<Lingua, string>>;
  vozes: Partial<Record<Lingua, Vozes>>;
  webhook_id: string | null;
  segredo_modelo_id: string | null;
  chave_elevenlabs: string | null;
  segredo_modelo: string | null;
  segredo_webhook: string | null;
};

/** estado_chamada() sem chamada: pode falar agora? */
export type Disponibilidade = {
  disponivel: boolean;
  motivo?: Exclude<Recusa, "sem_dados" | "terminada">;
  minutos_restantes: number;
  max_s: number;
  chamada_por_terminar?: string;
};
/** estado_chamada(chamada): a conversa até agora. */
export type Fala = { papel: "piloto" | "engenheiro"; especialista: IdEspecialista | null; texto: string };
export type EstadoPiloto = { estado: EstadoChamada; resta_s: number; falas: Fala[]; decisoes: Decisao[] };

// ---- HTTP: função `chamada` -------------------------------------------------------------

/** Do servidor do site (Authorization: SITE_SERVIDOR_TOKEN; X-Piloto: JWT do piloto). */
export type CorpoSite =
  | {
    acao: "ligar";
    sessao: string;
    lingua: Lingua;
    valores: Valor[];
    notas: string;
    participantes: IdEspecialista[];
    abertura: string;
    aviso: string;
  }
  | { acao: "religar"; chamada: string }
  | { acao: "fechar"; chamada: string };

/** Do Super Admin com 2FA (Authorization: o JWT dele, sem X-Piloto). */
export type CorpoAdmin =
  | { acao: "estado" }
  | { acao: "saldo" }
  | { acao: "aplicar_agente"; lingua: Lingua }
  | { acao: "ensaio_texto"; lingua: Lingua; texto: string };

export type ErroChamada = Recusa | "sem_creditos" | "falhou" | "pedido" | "sessao" | "sem_permissao";
export const STATUS_ERRO: Record<ErroChamada, number> = {
  pedido: 400, sessao: 401, sem_permissao: 403, plano: 403, idade: 403,
  em_curso: 409, terminada: 409, sem_dados: 422,
  tentativas: 429, limite_piloto: 429, teto: 429,
  falhou: 502, desligada: 503, sem_creditos: 503,
};
export type RespostaErro = { ok: false; erro: ErroChamada; chamada?: string };

export type Participante = { especialista: IdEspecialista; voz_id: string };
export type RespostaLigar = {
  ok: true;
  chamada: string;
  token: string;
  conversa: string;
  max_s: number;
  participantes: Participante[];
};

// ---- HTTP: função `chamada-modelo` (Chat Completions) -----------------------------------

/** O que se aproveita do pedido da ElevenLabs; o resto ignora-se. */
export type MensagemChat = { role: string; content?: unknown };
export type PedidoChat = { messages: MensagemChat[]; stream?: boolean };

/** Um pedaço da resposta (`data: <isto>\n\n`; o fim é `data: [DONE]\n\n`). */
export type PedacoChat = {
  id: string;
  object: "chat.completion.chunk";
  created: number;
  model: "lapsmate";
  choices: [{
    index: 0;
    delta: {
      role?: "assistant";
      content?: string;
      tool_calls?: [{ index: 0; id: string; type: "function"; function: { name: "end_call"; arguments: string } }];
    };
    finish_reason: null | "stop" | "tool_calls";
  }];
};

// ---- ElevenLabs -------------------------------------------------------------------------

/** Uma conversa lida da ElevenLabs (GET ou aviso final), já validada. */
export type LeituraConversa = {
  conversa: string;
  /** Só "done" e "failed" se liquidam. */
  estado: "initiated" | "in-progress" | "processing" | "done" | "failed";
  segundos: number;
  /** metadata.cost_fiat, em USD; null se ainda não vier. */
  custo_usd: number | null;
  /** O que se ouviu da última resposta, se foi interrompida; senão null. */
  ouvido: string | null;
  /** O que o piloto disse depois disso, sem ninguém lhe responder; null se não disse nada. */
  fala: string | null;
  /** A última resposta que está na transcrição, como se ouviu: "" se não há lá nenhuma, null se não há
   *  transcrição. A base de dados pode ter outra depois dessa: o piloto não a ouviu. */
  antes: string | null;
};
