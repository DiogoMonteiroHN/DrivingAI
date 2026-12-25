// A linha da conversa por voz do debrief (docs/CHAMADA.md, 2.1). Três entradas, todas por POST:
// - o servidor do site, com o SITE_SERVIDOR_TOKEN e o JWT do piloto (X-Piloto): ligar, religar e
//   fechar. Os valores e as notas da sessão só se aceitam daqui: um piloto não tem esse código;
// - o Super Admin com 2FA, com o JWT dele: estado, saldo, aplicar_agente e ensaio_texto;
// - /ronda (pg_cron): pública, ignora o corpo e responde sempre 204. O que há a acertar é a base de
//   dados que o diz, por isso repetir o pedido não faz nada.
// O bilhete só sai depois de a conversa a que pertence ficar ligada à chamada na base de dados.
// Toda a lógica está aqui (testada sem Supabase nem ElevenLabs); index.ts só liga ao Deno.

import { configAgente, podeConfigurar } from "../_shared/chamada-agente.ts";
import { acerto, clienteElevenLabs, lerAte } from "../_shared/chamada-elevenlabs.ts";
import {
  CABECALHO_CONVERSA, CABECALHO_LINGUA, type ConfigServidor, CONVERSA_ENSAIO, type ErroChamada, ESPECIALISTAS, GRUPO_VOZ,
  type IdEspecialista, LIMITES, type Lingua, LINGUAS, type PorAcertar, REF, type RespostaLigar, type ResultadoLigar,
  type ResultadoPedido, STATUS_ERRO, UUID, type Valor,
} from "../_shared/chamada-tipos.ts";
import { iguais, SEGREDO_MINIMO } from "../site-servidor/handler.ts";

/** Chama uma função da base de dados. Se falhar lança um erro só com o código (ex.: "22023"). */
export type Rpc = (nome: string, args?: Record<string, unknown>) => Promise<unknown>;

export interface Deps {
  /** SITE_SERVIDOR_TOKEN (null se não estiver posto). */
  segredoSite: string | null;
  /** SUPABASE_URL + "/functions/v1". */
  base: string;
  /** Com a service role. */
  rpc: Rpc;
  /** Com o JWT de quem pede: a base de dados decide por ele (Super Admin com 2FA; `falta_2fa` do piloto). */
  rpcDe(jwt: string): Rpc;
  /** O piloto deste JWT (null = inválido ou anónimo). Lança se o Auth estiver em baixo. */
  piloto(jwt: string): Promise<string | null>;
  pedir: typeof fetch;
}

/** Uma resposta de erro já decidida (só o código sai para fora). */
class Recusado extends Error {
  erro: ErroChamada;
  chamada: string | undefined;
  constructor(erro: ErroChamada, chamada?: string) {
    super(erro);
    this.erro = erro;
    this.chamada = chamada;
  }
}

const AVISO = /^[0-9A-Za-z._-]{1,40}$/;
/** Meia hora sem ninguém usar o bilhete: a conversa nunca aconteceu. */
const BILHETE_MORTO_S = 30 * 60;

const json = (status: number, corpo: unknown) =>
  new Response(JSON.stringify(corpo), { status, headers: { "Content-Type": "application/json", "Cache-Control": "no-store" } });
const recusa = (erro: ErroChamada, chamada?: string) => json(STATUS_ERRO[erro], { ok: false, erro, ...(chamada ? { chamada } : {}) });
/** Para os registos: só códigos nossos ("elevenlabs 500", "22023"), nunca a mensagem de outro erro. */
const codigo = (e: unknown) => (e instanceof Error && /^[\w ]{1,40}$/.test(e.message) ? e.message : "erro");
const bearer = (req: Request) => /^Bearer (.+)$/.exec(req.headers.get("Authorization") ?? "")?.[1] ?? "";

export async function handle(req: Request, d: Deps): Promise<Response> {
  if (req.method !== "POST") return json(405, { ok: false, erro: "pedido" });
  if (/\/ronda\/?$/.test(new URL(req.url).pathname)) {
    await ronda(d).catch((e) => console.error("chamada: ronda falhou", codigo(e)));
    return new Response(null, { status: 204 });
  }
  try {
    const jwt = req.headers.get("X-Piloto");
    return json(200, jwt === null ? await doAdmin(req, d) : await doSite(req, jwt, d));
  } catch (e) {
    if (e instanceof Response) return e;
    if (e instanceof Recusado) return recusa(e.erro, e.chamada);
    // Duas recusas da base de dados que só acontecem com um pedido mal feito.
    const c = codigo(e);
    if (c === "22023") return recusa("pedido");
    if (c === "42501") return recusa("sem_permissao");
    console.error("chamada: falhou", c);
    return recusa("falhou");
  }
}

/** O corpo, já como objeto. Só se lê depois de saber quem pede. */
async function lerCorpo(req: Request): Promise<Record<string, unknown>> {
  const texto = await lerAte(req, LIMITES.corpoChamada).catch(() => "");
  if (texto === null) throw json(413, { ok: false, erro: "pedido" });
  let c: unknown = null;
  try {
    c = JSON.parse(texto);
  } catch { /* pedido inválido */ }
  if (!c || typeof c !== "object" || Array.isArray(c)) throw new Recusado("pedido");
  return c as Record<string, unknown>;
}

// ---- Do site ---------------------------------------------------------------------------

async function doSite(req: Request, jwt: string, d: Deps): Promise<unknown> {
  if (!d.segredoSite || d.segredoSite.length < SEGREDO_MINIMO) {
    console.error("chamada: falta SITE_SERVIDOR_TOKEN (ou é curto demais)");
    throw new Recusado("falhou");
  }
  if (!(await iguais(bearer(req), d.segredoSite))) throw new Recusado("sem_permissao");
  const user = await d.piloto(jwt);
  if (!user) throw new Recusado("sessao");
  // O site já o confirma (sessaoCompleta); aqui outra vez, porque daqui em diante fala-se com a service
  // role, que não passa pelas regras dos dois passos. A pergunta é a mesma da base de dados.
  if (await d.rpcDe(jwt)("falta_2fa") !== false) throw new Recusado("sessao");
  const c = await lerCorpo(req);
  if (c.acao === "ligar") {
    return await abrir(d, user, await d.rpc("pedir_chamada", { p_user: user, ...lerLigar(c) }) as ResultadoPedido, true);
  }
  const chamada = c.chamada;
  if (typeof chamada !== "string" || !UUID.test(chamada)) throw new Recusado("pedido");
  if (c.acao === "religar") {
    return await abrir(d, user, await d.rpc("retomar_chamada", { p_user: user, p_chamada: chamada }) as ResultadoPedido, false);
  }
  if (c.acao === "fechar") {
    await d.rpc("terminar_chamada", { p_user: user, p_chamada: chamada, p_motivo: "piloto" });
    return { ok: true };
  }
  throw new Recusado("pedido");
}

/** Valida o pedido "ligar" e devolve os argumentos de pedir_chamada (sem campos a mais). */
function lerLigar(c: Record<string, unknown>): Record<string, unknown> {
  const texto = (v: unknown, min: number, max: number): v is string =>
    typeof v === "string" && v.length >= min && v.length <= max && !v.includes("\0");
  const especialista = (v: unknown): v is IdEspecialista => (ESPECIALISTAS as readonly unknown[]).includes(v);
  const { sessao, lingua, valores, notas, participantes, abertura, aviso } = c;
  const refs = new Set<string>();
  const lidos = (Array.isArray(valores) ? valores : []).slice(0, LIMITES.valores + 1).flatMap((v): Valor[] => {
    const { ref, texto: t, especialista: e } = (v ?? {}) as Record<string, unknown>;
    if (typeof ref !== "string" || !REF.test(ref) || refs.has(ref) || !texto(t, 1, LIMITES.valorTexto)) return [];
    if (e !== null && !especialista(e)) return [];
    refs.add(ref);
    return [{ ref, texto: t, especialista: e }];
  });
  const equipa = Array.isArray(participantes) ? participantes : [null];
  // Um por voz: dois especialistas com a mesma voz não se distinguiam (e isto também apanha repetidos).
  const vozes = new Set(equipa.filter(especialista).map((e) => GRUPO_VOZ[e]));
  if (
    typeof sessao !== "string" || !UUID.test(sessao) || !(LINGUAS as readonly unknown[]).includes(lingua) ||
    !Array.isArray(valores) || valores.length > LIMITES.valores || lidos.length !== valores.length ||
    !texto(notas, 0, LIMITES.notas) || equipa.length > LIMITES.participantes || vozes.size !== equipa.length ||
    !texto(abertura, 1, LIMITES.abertura) || typeof aviso !== "string" || !AVISO.test(aviso)
  ) throw new Recusado("pedido");
  return {
    p_sessao: sessao, p_lingua: lingua, p_valores: lidos, p_notas: notas, p_participantes: equipa,
    p_abertura: abertura, p_aviso: aviso,
  };
}

/** Do pedido aceite pela base de dados ao bilhete: saldo, bilhete e ligação da conversa à chamada.
 *  Se algo falhar numa chamada nova, termina-se já, para a reserva voltar ao piloto; uma que se
 *  estava a retomar fica como estava. */
async function abrir(d: Deps, user: string, pedido: ResultadoPedido, nova: boolean): Promise<RespostaLigar> {
  if (!pedido.ok) throw new Recusado(pedido.erro, pedido.chamada);
  const { chamada, max_s, agente, vozes } = pedido;
  try {
    const participantes = pedido.participantes.map((e) => ({ especialista: e, voz_id: vozes[GRUPO_VOZ[e]] }));
    const { config, api } = await ligacao(d);
    if (await api.saldo() <= config.creditos_reserva) throw new Recusado("sem_creditos");
    const bilhete = await api.bilhete(agente);
    const r = await d.rpc("ligar_conversa", { p_chamada: chamada, p_conversa: bilhete.conversa }) as ResultadoLigar | null;
    if (r?.ok !== true) throw new Error("conversa por ligar");
    return { ok: true, chamada, token: bilhete.token, conversa: bilhete.conversa, max_s, participantes };
  } catch (e) {
    const erro = e instanceof Recusado && e.erro === "sem_creditos" ? "sem_creditos" : "falhou";
    console.error("chamada: não ligou", codigo(e));
    if (nova) {
      // Se nem isto correr, a ronda termina-a (passaram os 2 minutos do prazo).
      await d.rpc("terminar_chamada", { p_user: user, p_chamada: chamada, p_motivo: erro })
        .catch((x) => console.error("chamada: reserva por devolver", codigo(x)));
    }
    throw new Recusado(erro);
  }
}

/** A configuração (com os segredos) e o cliente da ElevenLabs. */
async function ligacao(d: Deps) {
  const config = await d.rpc("config_chamada_servidor") as ConfigServidor;
  if (!config.chave_elevenlabs) throw new Recusado("desligada");
  return { config, api: clienteElevenLabs(config.chave_elevenlabs, d.pedir) };
}

// ---- Super Admin -----------------------------------------------------------------------

async function doAdmin(req: Request, d: Deps): Promise<unknown> {
  const rpc = d.rpcDe(bearer(req));
  if (await rpc("is_super_admin").catch(() => false) !== true) throw new Recusado("sem_permissao");
  const c = await lerCorpo(req);
  if (c.acao === "estado") return { ok: true, ...(await rpc("admin_chamada") as Record<string, unknown>) };
  if (c.acao === "saldo") {
    const { config, api } = await ligacao(d);
    return { ok: true, creditos: await api.saldo(), reserva: config.creditos_reserva };
  }
  if (!(LINGUAS as readonly unknown[]).includes(c.lingua)) throw new Recusado("pedido");
  const lingua = c.lingua as Lingua;
  if (c.acao === "aplicar_agente") return await aplicarAgente(d, rpc, lingua);
  if (c.acao === "ensaio_texto" && typeof c.texto === "string") {
    const texto = c.texto.trim();
    if (texto.length >= 1 && texto.length <= 300) return await ensaio(d, lingua, texto);
  }
  throw new Recusado("pedido");
}

/** Cria ou atualiza o agente de uma língua, com o segredo e o aviso do fim. Cada id guarda-se logo
 *  que existe: repetir continua onde parou e não cria segundos. Só toca no que está guardado: nunca
 *  lista nem muda outros agentes da conta. */
async function aplicarAgente(d: Deps, rpc: Rpc, lingua: Lingua): Promise<unknown> {
  const { config, api } = await ligacao(d);
  if (!podeConfigurar(lingua, config)) throw new Recusado("desligada");
  const guardar = async (mudanca: Partial<ConfigServidor>) => {
    await rpc("definir_chamada_config", { p: mudanca });
    Object.assign(config, mudanca);
  };
  await d.rpc("guardar_endereco_chamada", { p_endereco: `${d.base}/chamada` });

  // O segredo com que a ElevenLabs se identifica em `chamada-modelo`. Um segredo novo precisa de um
  // registo novo do lado deles: o antigo tinha outro valor.
  if (!config.segredo_modelo) {
    const bytes = crypto.getRandomValues(new Uint8Array(32));
    const novo = btoa(String.fromCharCode(...bytes)).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
    await rpc("guardar_segredo_chamada", { p_nome: "modelo", p_valor: novo });
    config.segredo_modelo = novo;
    config.segredo_modelo_id = null;
  }
  if (!config.segredo_modelo_id) {
    await guardar({ segredo_modelo_id: await api.criarSegredo("LapsMate chamada-modelo", config.segredo_modelo) });
  }

  const nomeAviso = "LapsMate chamada-fim";
  if (!config.webhook_id || !config.segredo_webhook) {
    const w = await api.criarWebhook(nomeAviso, `${d.base}/chamada-fim`);
    await rpc("guardar_segredo_chamada", { p_nome: "webhook", p_valor: w.segredo });
    config.segredo_webhook = w.segredo;
    await guardar({ webhook_id: w.id });
  }
  await api.ligarRepeticoes(config.webhook_id!, nomeAviso);

  const corpo = configAgente({ lingua, config, base: d.base });
  const atual = config.agentes[lingua];
  if (atual) {
    await api.mudarAgente(atual, corpo);
    return { ok: true, agente: atual, criado: false };
  }
  const agente = await api.criarAgente(corpo);
  await guardar({ agentes: { ...config.agentes, [lingua]: agente } });
  return { ok: true, agente, criado: true };
}

/** Uma pergunta por texto a `chamada-modelo`, com a conversa reservada do ensaio: não gasta voz nem
 *  escreve na base de dados. Mede a primeira palavra e o total. */
async function ensaio(d: Deps, lingua: Lingua, texto: string): Promise<unknown> {
  const { segredo_modelo } = await d.rpc("config_chamada_servidor") as ConfigServidor;
  if (!segredo_modelo) throw new Recusado("desligada");
  const inicio = performance.now();
  const passou = () => Math.round(performance.now() - inicio);
  const r = await d.pedir(`${d.base}/chamada-modelo`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${segredo_modelo}`,
      "Content-Type": "application/json",
      [CABECALHO_CONVERSA]: CONVERSA_ENSAIO,
      [CABECALHO_LINGUA]: lingua,
    },
    body: JSON.stringify({ model: "lapsmate", stream: true, messages: [{ role: "user", content: texto }] }),
    redirect: "error",
    signal: AbortSignal.timeout(20_000),
  });
  if (r.status !== 200 || !r.body) throw new Error(`modelo ${r.status}`);
  let resposta = "";
  let primeira: number | null = null;
  let resto = "";
  let lidos = 0;
  for await (const bocado of r.body.pipeThrough(new TextDecoderStream())) {
    if ((lidos += bocado.length) > LIMITES.corpoChamada) throw new Error("modelo resposta");
    const linhas = (resto + bocado).split("\n");
    resto = linhas.pop()!;
    for (const linha of linhas) {
      const dito = linha.startsWith("data: {") ? falaDoPedaco(linha.slice(6)) : "";
      if (dito) primeira ??= passou();
      resposta += dito;
    }
  }
  if (primeira === null) throw new Error("modelo resposta");
  return { ok: true, resposta: resposta.trim(), ms_primeira: primeira, ms_total: passou() };
}

/** O que se diz num pedaço da resposta: o texto, ou a despedida que vai no end_call. */
function falaDoPedaco(linha: string): string {
  try {
    const delta = JSON.parse(linha).choices[0].delta;
    if (typeof delta.content === "string") return delta.content;
    const despedida = delta.tool_calls ? JSON.parse(delta.tool_calls[0].function.arguments).message : null;
    return typeof despedida === "string" ? despedida : "";
  } catch {
    return "";
  }
}

// ---- Ronda -----------------------------------------------------------------------------

/** De 5 em 5 minutos: a base de dados fecha o que passou do prazo e diz que conversas falta ler ou
 *  apagar na ElevenLabs. Uma que falhe fica para a ronda seguinte e não estraga as outras. */
async function ronda(d: Deps): Promise<void> {
  // Primeiro isto: fechar as chamadas perdidas não depende da ElevenLabs nem da chave.
  const lista = await d.rpc("chamadas_por_acertar") as PorAcertar[];
  if (lista.length === 0) return;
  const { api } = await ligacao(d);
  await Promise.all(lista.map((x) => acertar(d, api, x).catch((e) => console.error("chamada: por acertar", codigo(e)))));
}

async function acertar(d: Deps, api: ReturnType<typeof clienteElevenLabs>, x: PorAcertar): Promise<void> {
  if (x.acao === "apagar") {
    await api.apagar(x.conversa);
    await d.rpc("conversa_apagada", { p_conversa: x.conversa });
    return;
  }
  const c = await api.conversa(x.conversa);
  if (c && (c.estado === "done" || c.estado === "failed")) {
    await d.rpc("liquidar_conversa", acerto(c));
  } else if ((!c || c.estado === "initiated") && !x.com_falas && x.idade_s > BILHETE_MORTO_S) {
    await d.rpc("liquidar_conversa", acerto({ conversa: x.conversa, segundos: 0, custo_usd: 0, ouvido: null, fala: null, antes: null }));
  }
}
