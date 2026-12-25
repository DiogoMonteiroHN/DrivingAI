/** Conversa por voz no debrief: a lógica da rota do site (`S debrief/conversa/route.ts`), sem Next
 *  nem Supabase (tudo entra por `Deps`; testada com node --test). O contrato é o de conversa-tipos.ts
 *  e docs/CHAMADA.md.
 *
 *  O browser só escolhe a ação, a língua e a conversa: os valores, as notas e a abertura saem da
 *  base de dados com a sessão do piloto (RLS), e o segredo do site nunca sai daqui. O que a função
 *  `chamada` e a base de dados respondem verifica-se campo a campo antes de ir para o browser. Nos
 *  registos só entram códigos: nem falas, nem ids, nem bilhetes. */
import type { montarConversa } from "./chamada-valores.ts";
import {
  AVISO_CONVERSA, type ConversaAberta, type ConversaRecusada, type DisponibilidadeConversa, type ErroConversa, erroConversa,
  type EstadoConversa, type LinguaConversa, linguaConversa, type MotivoIndisponivel, type PedidoConversa, STATUS_CONVERSA,
} from "./conversa-tipos.ts";
import { TIPOS_DECISAO, type TipoDecisao } from "./debrief.ts";
import { ESPECIALISTAS, type IdEspecialista } from "./equipa-sessao.ts";
import { type Ambiente, configSiteServidor } from "./site-servidor.ts";

export const MAX_PEDIDO = 2048;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** Quem pede: o id e o JWT dele. "sessao": não entrou, ou falta-lhe o segundo passo. */
export type Piloto = { id: string; jwt: string };
type Leitura = { data: unknown; codigo: string | null };
export type Deps = {
  /** null: o site está sem Supabase configurado. */
  piloto(): Promise<Piloto | "sessao" | null>;
  /** Aceitou a versão atual dos Termos? As páginas da conta já o exigem; a rota pede-se sem passar por elas. */
  termos(piloto: Piloto): Promise<boolean>;
  /** `estado_chamada` com a sessão do piloto; em erro, o código do PostgREST. */
  estado(chamada: string | null, lingua: LinguaConversa): Promise<Leitura>;
  /** O id da sessão desta conversa, lido com a sessão do piloto (RLS); null se não a há ou não é dele. */
  sessaoDe(chamada: string): Promise<Leitura>;
  /** O que se manda da sessão. "falhou": não se conseguiu ler (ou não é deste piloto). */
  preparar(piloto: Piloto, sessao: string, lingua: LinguaConversa): Promise<ReturnType<typeof montarConversa> | "falhou">;
  /** Quanto falta (ms) para este piloto poder pedir outra vez; 0 = pode já. */
  espera(piloto: string, que: "ler" | "abrir" | "fechar"): number;
  env: Ambiente;
  pedir: typeof fetch;
};
export type Resposta = { status: number; corpo: unknown };

/** Quem tem o segundo passo ligado e não o passou nesta sessão não abre nada. `fatores` são os que o
 *  servidor de Auth devolve (getUser), nunca os do cookie, que quem pede pode mudar. */
export const faltaSegundoPasso = (fatores: readonly { status: string }[] | undefined, nivel: string | null | undefined): boolean =>
  (fatores ?? []).some((f) => f.status === "verified") && nivel !== "aal2";

const recusa = (erro: ErroConversa, chamada?: string): Resposta =>
  ({ status: STATUS_CONVERSA[erro], corpo: { ok: false, erro, ...(chamada ? { chamada } : {}) } satisfies ConversaRecusada });
const objeto = (x: unknown): Record<string, unknown> | null => (x && typeof x === "object" && !Array.isArray(x) ? (x as Record<string, unknown>) : null);
const inteiro = (x: unknown, max: number): x is number => typeof x === "number" && Number.isInteger(x) && x >= 0 && x <= max;
const uuid = (x: unknown): x is string => typeof x === "string" && UUID.test(x);
const especialista = (x: unknown): x is IdEspecialista => (ESPECIALISTAS as readonly unknown[]).includes(x);
const texto = (x: unknown, max: number): x is string => typeof x === "string" && x.length > 0 && x.length <= max;

// ---- O pedido ------------------------------------------------------------------------------

/** O pedido veio de uma página deste site? O browser diz sempre `sec-fetch-site`; um que não o diga
 *  tem de vir sem `Origin` ou com o nosso. */
export function doProprioSite(cabecalhos: Headers, origemCerta: (origem: string | null) => boolean): boolean {
  const s = cabecalhos.get("sec-fetch-site");
  return s === null ? origemCerta(cabecalhos.get("origin")) : s === "same-origin";
}

/** Lê o corpo até `max` bytes; null se for maior ou não se conseguir ler. */
async function lerCorpo(req: Request, max: number): Promise<string | null> {
  if (Number(req.headers.get("content-length") ?? "0") > max || !req.body) return null;
  const leitor = req.body.getReader();
  const pedacos: Uint8Array[] = [];
  let total = 0;
  try {
    for (;;) {
      const { done, value } = await leitor.read();
      if (done) break;
      total += value.length;
      if (total > max) {
        await leitor.cancel();
        return null;
      }
      pedacos.push(value);
    }
    return new TextDecoder("utf-8", { fatal: true }).decode(Buffer.concat(pedacos));
  } catch {
    return null;
  }
}

/** O pedido do browser, só com os campos que existem; null se não for um deles. O aviso só se
 *  confirma depois (uma versão antiga tem um erro próprio). */
export function lerPedido(corpo: string | null): PedidoConversa | null {
  let x: Record<string, unknown> | null = null;
  try {
    x = objeto(JSON.parse(corpo ?? ""));
  } catch {
    return null;
  }
  if (!x) return null;
  const so = (...campos: string[]) => Object.keys(x).length === campos.length && campos.every((c) => Object.hasOwn(x, c));
  const { acao, lingua, aviso, chamada } = x;
  if (acao === "ligar") return so("acao", "lingua", "aviso") && linguaConversa(lingua) && texto(aviso, 40) ? { acao, lingua, aviso } : null;
  if ((acao === "religar" || acao === "fechar") && so("acao", "chamada") && uuid(chamada)) return { acao, chamada };
  return null;
}

// ---- O que vem da base de dados e da função --------------------------------------------------

const MOTIVOS: readonly MotivoIndisponivel[] = ["desligada", "plano", "idade", "em_curso", "tentativas", "limite_piloto", "teto"];
/** Enquanto a migração da conversa não estiver na base de dados, é como estar desligada. */
const DESLIGADA: DisponibilidadeConversa = { disponivel: false, motivo: "desligada", minutos_restantes: 0, max_s: 0 };
/** A função ou a tabela não existem: PostgREST (não as conhece) ou Postgres. */
const SEM_MIGRACAO = new Set(["PGRST202", "42883", "PGRST205", "42P01"]);

export function lerDisponibilidade(x: unknown): DisponibilidadeConversa | null {
  const o = objeto(x);
  if (!o || typeof o.disponivel !== "boolean") return null;
  const minutos = o.minutos_restantes;
  if (typeof minutos !== "number" || !Number.isFinite(minutos) || minutos < 0 || !inteiro(o.max_s, 3600)) return null;
  const motivo = MOTIVOS.find((m) => m === o.motivo);
  // Sem motivo conhecido também não se diz que pode.
  if (!o.disponivel && !motivo) return null;
  return {
    disponivel: o.disponivel, ...(o.disponivel ? {} : { motivo }), minutos_restantes: minutos, max_s: o.max_s,
    ...(uuid(o.chamada_por_terminar) ? { chamada_por_terminar: o.chamada_por_terminar } : {}),
  };
}

const ESTADOS = ["a_tocar", "aberta", "terminada", "liquidada", "sem_efeito"] as const;
export function lerEstado(x: unknown): EstadoConversa | null {
  const o = objeto(x);
  const estado = ESTADOS.find((e) => e === o?.estado);
  if (!o || !estado || !inteiro(o.resta_s, 3600) || !Array.isArray(o.falas) || !Array.isArray(o.decisoes)) return null;
  // Uma fala ou decisão estranha cai sozinha: as outras continuam a ver-se.
  return {
    estado, resta_s: o.resta_s,
    falas: o.falas.flatMap((f) => {
      const { papel, especialista: e, texto: t } = objeto(f) ?? {};
      if ((papel !== "piloto" && papel !== "engenheiro") || !texto(t, 8000)) return [];
      return [{ papel, especialista: papel === "engenheiro" && especialista(e) ? e : null, texto: t }];
    }),
    decisoes: o.decisoes.flatMap((d) => {
      const { tipo, texto: t } = objeto(d) ?? {};
      return (TIPOS_DECISAO as readonly unknown[]).includes(tipo) && texto(t, 1000) ? [{ tipo: tipo as TipoDecisao, texto: t }] : [];
    }),
  };
}

/** A resposta de `ligar` e `religar`, só com os campos do contrato; null se algum não servir. */
export function lerAberta(x: unknown): ConversaAberta | null {
  const o = objeto(x);
  if (o?.ok !== true || !uuid(o.chamada) || !inteiro(o.max_s, 3600) || o.max_s === 0) return null;
  if (typeof o.token !== "string" || !/^[\x21-\x7e]{8,8000}$/.test(o.token)) return null;
  if (typeof o.conversa !== "string" || !/^[A-Za-z0-9_-]{8,80}$/.test(o.conversa)) return null;
  if (!Array.isArray(o.participantes) || o.participantes.length > 3) return null;
  const participantes = o.participantes.flatMap((p) => {
    const { especialista: e, voz_id } = objeto(p) ?? {};
    return especialista(e) && typeof voz_id === "string" && /^[A-Za-z0-9_-]{8,64}$/.test(voz_id) ? [{ especialista: e, voz_id }] : [];
  });
  if (participantes.length !== o.participantes.length) return null;
  return { ok: true, chamada: o.chamada, token: o.token, conversa: o.conversa, max_s: o.max_s, participantes };
}

/** Pede à função `chamada`. Com `ok: false`, o erro já é um dos que o piloto pode ver. */
async function chamar(d: Deps, piloto: Piloto, corpo: Record<string, unknown>, ms: number): Promise<{ ok: true; x: unknown } | { ok: false; r: Resposta }> {
  const cfg = configSiteServidor(d.env);
  if (!cfg) return { ok: false, r: recusa("desligada") };
  let status = 0;
  let x: Record<string, unknown> | null = null;
  try {
    const r = await d.pedir(cfg.url.replace(/site-servidor$/, "chamada"), {
      method: "POST",
      headers: { "Content-Type": "application/json", Authorization: `Bearer ${cfg.segredo}`, apikey: cfg.anon, "X-Piloto": piloto.jwt },
      body: JSON.stringify(corpo),
      signal: AbortSignal.timeout(ms),
      cache: "no-store",
      redirect: "error",
    });
    status = r.status;
    x = objeto(await r.json().catch(() => null));
  } catch {
    console.error("conversa: a função não respondeu", corpo.acao);
    return { ok: false, r: recusa("falhou") };
  }
  if (status === 200 && x?.ok === true) return { ok: true, x };
  const erro = erroConversa(x?.erro) ? x.erro : null;
  // Um pedido mal feito ou o segredo errado são problemas nossos: o piloto só vê "falhou".
  if (erro === null || erro === "pedido" || erro === "sem_permissao" || erro === "aviso") {
    console.error("conversa: pedido recusado", corpo.acao, status, erro ?? "");
    return { ok: false, r: recusa("falhou") };
  }
  return { ok: false, r: recusa(erro, uuid(x?.chamada) ? x.chamada : undefined) };
}

// ---- As duas entradas ------------------------------------------------------------------------

/** Esta conversa é desta sessão? null = é. A de outra sessão (ou de outro piloto) responde como uma
 *  que não existe: nesta página não se mostram nem se continuam falas de outro debrief. */
async function foraDaSessao(chamada: string, sessao: string, d: Deps): Promise<Resposta | null> {
  const { data, codigo } = await d.sessaoDe(chamada);
  if (codigo === null) return data === sessao ? null : recusa("pedido");
  if (SEM_MIGRACAO.has(codigo)) return recusa("desligada");
  console.error("conversa: sessão da conversa indisponível", codigo);
  return recusa("falhou");
}

/** GET: se pode falar agora; com `?chamada=<uuid>`, a conversa até agora (só as desta sessão). */
export async function responderGet(chamada: string | null, sessao: string, lingua: LinguaConversa, d: Deps): Promise<Resposta> {
  if (!uuid(sessao) || (chamada !== null && !uuid(chamada))) return recusa("pedido");
  const piloto = await d.piloto();
  if (piloto === null) return chamada === null ? { status: 200, corpo: DESLIGADA } : recusa("desligada");
  if (piloto === "sessao") return recusa("sessao");
  if (d.espera(piloto.id, "ler") > 0) return recusa("tentativas");
  const [{ data, codigo }, fora] = await Promise.all([d.estado(chamada, lingua), chamada === null ? null : foraDaSessao(chamada, sessao, d)]);
  if (fora) return fora;
  if (codigo !== null) {
    if (SEM_MIGRACAO.has(codigo)) return chamada === null ? { status: 200, corpo: DESLIGADA } : recusa("desligada");
    console.error("conversa: estado indisponível", codigo);
    return recusa("falhou");
  }
  // A conversa de outro piloto e uma que não existe respondem igual.
  if (chamada !== null && data === null) return recusa("pedido");
  const corpo = chamada === null ? lerDisponibilidade(data) : lerEstado(data);
  if (corpo) return { status: 200, corpo };
  console.error("conversa: estado que não se percebe");
  return recusa("falhou");
}

/** POST: ligar, religar ou fechar. */
export async function responderPost(req: Request, sessao: string, d: Deps): Promise<Resposta> {
  if (!uuid(sessao) || !/^application\/json\b/i.test(req.headers.get("content-type") ?? "")) return recusa("pedido");
  const pedido = lerPedido(await lerCorpo(req, MAX_PEDIDO));
  if (!pedido) return recusa("pedido");
  if (pedido.acao === "ligar" && pedido.aviso !== AVISO_CONVERSA) return recusa("aviso");
  const piloto = await d.piloto();
  if (piloto === null) return recusa("desligada");
  if (piloto === "sessao") return recusa("sessao");

  // Fechar passa sempre, também sem os Termos novos: pode vir do browser a sair da página. Só trava
  // um programa a repetir (o limite dele é à parte, muito acima do uso). Serve também para uma conversa
  // de outra sessão ("Terminar essa e começar outra"); a função confirma o dono.
  if (pedido.acao === "fechar") {
    if (d.espera(piloto.id, "fechar") > 0) return recusa("tentativas");
    const r = await chamar(d, piloto, { acao: "fechar", chamada: pedido.chamada }, 15_000);
    return r.ok ? { status: 200, corpo: { ok: true } } : r.r;
  }
  if (d.espera(piloto.id, "abrir") > 0) return recusa("tentativas");
  if (!(await d.termos(piloto))) return recusa("sessao");
  let corpo: Record<string, unknown>;
  if (pedido.acao === "religar") {
    const fora = await foraDaSessao(pedido.chamada, sessao, d);
    if (fora) return fora;
    corpo = { acao: "religar", chamada: pedido.chamada };
  } else {
    const s = await d.preparar(piloto, sessao, pedido.lingua);
    if (s === "falhou") return recusa("falhou");
    if (!s) return recusa("sem_dados");
    corpo = { acao: "ligar", sessao, lingua: pedido.lingua, aviso: AVISO_CONVERSA, ...s };
  }
  // A função fala com a base de dados e duas vezes com a ElevenLabs (até 8 s cada).
  const r = await chamar(d, piloto, corpo, 35_000);
  if (!r.ok) return r.r;
  const aberta = lerAberta(r.x);
  if (aberta) return { status: 200, corpo: aberta };
  console.error("conversa: resposta da função que não se percebe");
  return recusa("falhou");
}
