/** Conversa por voz no debrief: o que a rota (`S debrief/conversa/route.ts`) e o ecrã partilham.
 *  Só tipos, limites e códigos; sem segredos e sem rede (também vai para o browser). O contrato do
 *  servidor é o de docs/CHAMADA.md e `supabase/functions/_shared/chamada-tipos.ts`: um teste
 *  confirma que as listas daqui são as de lá. */
import type { Decisao } from "./debrief.ts";
import type { IdEspecialista } from "./equipa-sessao.ts";

/** A versão do aviso que o piloto lê antes de falar. Texto novo = versão nova: quem ainda tem a
 *  página antiga aberta recebe o erro `aviso` e lê-o outra vez. */
export const AVISO_CONVERSA = "2026-12-24";

export const LINGUAS_CONVERSA = ["pt-PT", "pt-BR", "es-ES", "en-GB"] as const;
export type LinguaConversa = (typeof LINGUAS_CONVERSA)[number];
export const linguaConversa = (x: unknown): x is LinguaConversa => (LINGUAS_CONVERSA as readonly unknown[]).includes(x);

/** O status HTTP de cada recusa da rota. Os códigos são os da função `chamada`, mais `aviso`. */
export const STATUS_CONVERSA = {
  pedido: 400, sessao: 401, sem_permissao: 403, plano: 403, idade: 403,
  aviso: 409, em_curso: 409, terminada: 409, sem_dados: 422,
  tentativas: 429, limite_piloto: 429, teto: 429,
  falhou: 502, desligada: 503, sem_creditos: 503,
} as const;
export type ErroConversa = keyof typeof STATUS_CONVERSA;
export const erroConversa = (x: unknown): x is ErroConversa => typeof x === "string" && Object.hasOwn(STATUS_CONVERSA, x);
/** O que o ecrã mostra: os da rota e os que só acontecem no browser. */
export type ErroEcra = ErroConversa | "microfone" | "rede";

/** GET: pode falar agora? `motivo` só quando não pode. */
export type MotivoIndisponivel = "desligada" | "plano" | "idade" | "em_curso" | "tentativas" | "limite_piloto" | "teto";
export type DisponibilidadeConversa = {
  disponivel: boolean;
  motivo?: MotivoIndisponivel;
  minutos_restantes: number;
  max_s: number;
  /** A conversa que ficou aberta (só com o motivo `em_curso`). */
  chamada_por_terminar?: string;
};

/** GET ?chamada=<uuid>: a conversa até agora. */
export type EstadoChamada = "a_tocar" | "aberta" | "terminada" | "liquidada" | "sem_efeito";
export type FalaConversa = { papel: "piloto" | "engenheiro"; especialista: IdEspecialista | null; texto: string };
export type EstadoConversa = { estado: EstadoChamada; resta_s: number; falas: FalaConversa[]; decisoes: Decisao[] };

/** POST: o que o browser manda. */
export type PedidoConversa =
  | { acao: "ligar"; lingua: LinguaConversa; aviso: string }
  | { acao: "religar"; chamada: string }
  | { acao: "fechar"; chamada: string };

export type ParticipanteConversa = { especialista: IdEspecialista; voz_id: string };
/** A resposta a `ligar` e `religar`. `token` é um bilhete de uso único, só desta conversa. */
export type ConversaAberta = {
  ok: true;
  chamada: string;
  token: string;
  conversa: string;
  max_s: number;
  participantes: ParticipanteConversa[];
};
export type ConversaRecusada = { ok: false; erro: ErroConversa; chamada?: string };
