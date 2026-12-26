// A "nuvem" do ensaio da conversa por voz: um servidor em 127.0.0.1 que faz de Supabase (Auth e
// REST, por cima do Postgres local), de ElevenLabs e de IA. Só o que docs/CHAMADA.md diz que se
// usa; um pedido que não esteja aqui dá 404. Todos os ids, segredos e números são inventados.

import { execFile } from "node:child_process";
import { createHmac } from "node:crypto";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { promisify } from "node:util";

export const PROJETO = "https://projeto.exemplo";
export const ANON = "chave-anon-sintetica";
export const SERVICO = "chave-de-servico-sintetica";
export const ADMIN = "00000000-0000-4000-8000-0000000000a0";
/** O JWT sintético de uma conta. */
export const jwtDe = (id: string) => `jwt.sintetico.${id}`;
const idDe = (autorizacao: string) => /^Bearer jwt\.sintetico\.([0-9a-f-]{36})$/.exec(autorizacao)?.[1];

// ---- Supabase --------------------------------------------------------------------------

const correr = promisify(execFile);
/** Corre SQL como dono da base de dados do ensaio (as variáveis PG* dizem qual é). */
export async function sql(texto: string): Promise<string> {
  const { stdout } = await correr("psql", ["-X", "-q", "-t", "-A", "-v", "ON_ERROR_STOP=1", "-c", texto], { maxBuffer: 1 << 24 })
    .catch((e) => Promise.reject(new Error(e.stderr || e.code)));
  return stdout.trim();
}
/** O resultado de uma pergunta, como JSON (uma linha, uma coluna). */
export const ler = async (pergunta: string) => JSON.parse(await sql(`select to_jsonb(x.v) from (${pergunta}) x (v)`) || "null");
const texto = (v: string) => `'${v.replaceAll("'", "''")}'`;

/** Uma função da base de dados, chamada por `quem` (service_role ou o id de uma conta). */
export async function rpc(quem: string, nome: string, args: Record<string, unknown> = {}): Promise<{ dados?: unknown; erro?: string }> {
  const aal = quem === ADMIN ? "aal2" : "aal1";
  return JSON.parse(await sql(`select public.ensaio_rpc(${texto(quem)}, ${texto(aal)}, ${texto(nome)}, ${texto(JSON.stringify(args))}::jsonb)`));
}

// ---- ElevenLabs ------------------------------------------------------------------------

export const CHAVE_ELEVENLABS = "chave_sintetica_da_elevenlabs_0000";
type Agente = {
  conversation_config: {
    turn: { silence_end_call_timeout: number };
    conversation: { max_duration_seconds: number };
    agent: { prompt: { custom_llm: { url: string; api_key: { secret_id: string }; request_headers: Record<string, string | { variable_name: string }> } } };
  };
  platform_settings: { workspace_overrides: { webhooks: { post_call_webhook_id: string } } };
};
type Mensagem = { role: "user" | "assistant"; content: string };
export type Dito = { pedacos: string[]; fim: { reason: string; message?: string } | null };

/** Uma conversa do lado da ElevenLabs: é o agente de voz que pergunta à nossa função o que dizer. */
export class Conversa {
  id: string;
  estado = "initiated";
  segundos = 0;
  /** Há quanto tempo o piloto não fala. */
  calado = 0;
  usd: number | null = null;
  mensagens: Mensagem[] = [];
  /** As respostas que o piloto interrompeu. */
  cortadas = new Set<Mensagem>();
  nuvem: Nuvem;
  agente: Agente;
  constructor(id: string, nuvem: Nuvem, agente: Agente) {
    this.id = id;
    this.nuvem = nuvem;
    this.agente = agente;
  }

  /** O pedido de uma resposta, com o endereço, o segredo e os cabeçalhos que pusemos no agente. */
  perguntar(piloto: string | null, sinal?: AbortSignal): Promise<Response> {
    const llm = this.agente.conversation_config.agent.prompt.custom_llm;
    const cabecalhos = Object.entries(llm.request_headers).map(([nome, v]) => [nome, typeof v === "string" ? v : v.variable_name === "system__conversation_id" ? this.id : ""]);
    return this.nuvem.pedir(`${llm.url}/chat/completions`, {
      method: "POST",
      headers: { ...Object.fromEntries(cabecalhos), "Content-Type": "application/json", Authorization: `Bearer ${this.nuvem.segredos.get(llm.api_key.secret_id)}` },
      body: JSON.stringify({
        model: "lapsmate", stream: true, user_id: "ignorar", tools: [{ type: "function", function: { name: "end_call", parameters: {} } }],
        messages: [{ role: "system", content: "ignorar" }, ...this.mensagens, ...(piloto === null ? [] : [{ role: "user", content: piloto }])],
      }),
      signal: sinal,
    });
  }

  /** O piloto fala (null: não disse nada) e ouve a resposta até ao fim. */
  async falar(piloto: string | null = null): Promise<Dito> {
    if (this.estado === "done") throw new Error("a ElevenLabs já cortou a conversa");
    this.estado = "in-progress";
    if (piloto !== null) this.calado = 0;
    const { pedacos, fim } = await this.ler(await this.perguntar(piloto));
    if (piloto !== null) this.mensagens.push({ role: "user", content: piloto });
    const dito = [...pedacos, fim?.message ?? ""].join("").trim();
    if (dito) this.mensagens.push({ role: "assistant", content: dito });
    return { pedacos, fim };
  }

  /** Percebe `mal`, pede a resposta, corrige para `bem` e pede outra sem largar a primeira. Diz a primeira, e é a fala dela
   *  que fica na transcrição (visto a 26/12/2026). A primeira só acaba de se escrever quando se chama `acaba`. */
  async corrigir(mal: string, bem: string, acaba: () => void): Promise<{ dita: Dito; calada: Dito }> {
    const antes = this.nuvem.pedidosIA.length;
    const primeira = this.perguntar(mal);
    while (this.nuvem.pedidosIA.length === antes) await new Promise((r) => setTimeout(r, 5));
    const calada = await this.ler(await this.perguntar(bem));
    acaba();
    const dita = await this.ler(await primeira);
    this.mensagens.push({ role: "user", content: mal }, { role: "assistant", content: dita.pedacos.join("").trim() });
    return { dita, calada };
  }

  private async ler(r: Response): Promise<Dito> {
    if (r.status !== 200 || r.headers.get("Content-Type") !== "text/event-stream") throw new Error(`chamada-modelo ${r.status}`);
    const linhas = (await r.text()).split("\n\n");
    if (linhas.pop() !== "" || linhas.pop() !== "data: [DONE]") throw new Error("resposta sem fim");
    const escolhas = linhas.map((l) => JSON.parse(l.slice(6)).choices[0]);
    const chamada = escolhas.flatMap((e) => e.delta.tool_calls ?? [])[0];
    if (escolhas.at(-1).finish_reason !== (chamada ? "tool_calls" : "stop")) throw new Error("finish_reason errado");
    const pedacos = escolhas.flatMap((e) => e.delta.content ?? []);
    const fim = chamada ? JSON.parse(chamada.function.arguments) : null;
    return { pedacos, fim };
  }

  /** Pede uma resposta e a ligação cai depois de `frases` frases (0: assim que a IA recebe o pedido). */
  async largar(piloto: string, frases: number): Promise<void> {
    const corte = new AbortController();
    const antes = this.nuvem.pedidosIA.length;
    const pedido = this.perguntar(piloto, corte.signal);
    while (this.nuvem.pedidosIA.length === antes) await new Promise((r) => setTimeout(r, 5));
    const leitor = frases ? (await pedido).body!.getReader() : null;
    for (let lido = ""; lido.split('"content"').length <= frases;) lido += new TextDecoder().decode((await leitor!.read()).value);
    corte.abort();
    await pedido.catch(() => {});
  }

  /** O piloto ainda diz isto e desliga: fica na transcrição, sem ninguém pedir uma resposta. */
  desligar(fala: string): void {
    this.mensagens.push({ role: "user", content: fala });
  }

  /** O relógio anda: a ElevenLabs corta a conversa num dos dois limites do agente. */
  passar(segundos: number): void {
    if (this.estado !== "in-progress") return;
    this.segundos += segundos;
    this.calado += segundos;
    const { conversation, turn } = this.agente.conversation_config;
    if (this.segundos >= conversation.max_duration_seconds || this.calado >= turn.silence_end_call_timeout) this.estado = "done";
  }

  /** O piloto falou por cima da última resposta: só ouviu isto. */
  interromper(ouvido: string): void {
    this.mensagens.at(-1)!.content = ouvido;
    this.cortadas.add(this.mensagens.at(-1)!);
  }

  /** O piloto falou por cima da última resposta antes de ouvir alguma coisa, e a ElevenLabs não a conta ([?19]). */
  naoOuvir(): void {
    this.mensagens.pop();
  }

  /** Desligou com a resposta a chegar: fica na transcrição, interrompida e sem texto ([?19]). */
  semResposta(): void {
    this.mensagens.push({ role: "assistant", content: "" });
    this.interromper("");
  }

  acabar(segundos: number, usd: number | null): void {
    Object.assign(this, { estado: "done", segundos, usd });
  }

  dados(): unknown {
    return {
      agent_id: "agent_sintetico01", conversation_id: this.id, status: this.estado,
      metadata: { call_duration_secs: this.segundos, cost: 1000, cost_fiat: this.usd, termination_reason: "end_call" },
      transcript: this.mensagens.map((m, i) => ({
        role: m.role === "user" ? "user" : "agent", message: m.content, original_message: null,
        interrupted: this.cortadas.has(m), time_in_call_secs: i,
      })),
    };
  }

  /** O aviso do fim, assinado. Devolve o código da resposta. */
  async avisar(): Promise<number> {
    const { url, segredo } = this.nuvem.webhooks.get(this.agente.platform_settings.workspace_overrides.webhooks.post_call_webhook_id)!;
    const t = Math.floor(Date.now() / 1000);
    const corpo = JSON.stringify({ type: "post_call_transcription", event_timestamp: t, data: this.dados() });
    const v0 = createHmac("sha256", segredo).update(`${t}.${corpo}`).digest("hex");
    const r = await this.nuvem.pedir(url, { method: "POST", headers: { "ElevenLabs-Signature": `t=${t},v0=${v0}` }, body: corpo });
    await r.body?.cancel();
    return r.status;
  }
}

// ---- IA --------------------------------------------------------------------------------

/** Uma resposta da IA: o texto e as ferramentas, ou um erro HTTP. `pausa`: escreve tantos caracteres
 *  e fica à espera antes de continuar. */
export type RespostaIA = { texto?: string; ferramentas?: [nome: string, entrada: unknown][]; erro?: number; pausa?: [caracteres: number, ate: Promise<void>] };
export const USO = { input_tokens: 40, cache_creation_input_tokens: 300, cache_read_input_tokens: 900 };
export const SAIDA = 60;

async function responderIA(r: RespostaIA, res: ServerResponse): Promise<void> {
  if (r.erro) {
    return void res.writeHead(r.erro, { "Content-Type": "application/json" }).end(JSON.stringify({ type: "error", error: { type: "overloaded_error", message: "x" } }));
  }
  res.writeHead(200, { "Content-Type": "text/event-stream" });
  const evento = (e: { type: string } & Record<string, unknown>) => res.write(`event: ${e.type}\ndata: ${JSON.stringify(e)}\n\n`);
  evento({ type: "message_start", message: { id: "msg_sintetica", type: "message", role: "assistant", model: "x", content: [], stop_reason: null, stop_sequence: null, usage: { ...USO, output_tokens: 1 } } });
  evento({ type: "content_block_start", index: 0, content_block: { type: "text", text: "" } });
  // Aos bocados, para as referências e as etiquetas chegarem partidas.
  const escrever = (t: string) => t.match(/[^]{1,7}/g)?.forEach((text) => evento({ type: "content_block_delta", index: 0, delta: { type: "text_delta", text } }));
  const [n, ate] = r.pausa ?? [0];
  escrever(r.texto!.slice(0, n));
  await ate;
  escrever(r.texto!.slice(n));
  evento({ type: "content_block_stop", index: 0 });
  (r.ferramentas ?? []).forEach(([name, entrada], i) => {
    evento({ type: "content_block_start", index: i + 1, content_block: { type: "tool_use", id: `toolu_${i}`, name, input: {} } });
    evento({ type: "content_block_delta", index: i + 1, delta: { type: "input_json_delta", partial_json: JSON.stringify(entrada) } });
    evento({ type: "content_block_stop", index: i + 1 });
  });
  evento({ type: "message_delta", delta: { stop_reason: r.ferramentas ? "tool_use" : "end_turn", stop_sequence: null }, usage: { output_tokens: SAIDA } });
  evento({ type: "message_stop" });
  res.end();
}

// ---- O servidor ------------------------------------------------------------------------

export class Nuvem {
  /** Onde correm as nossas funções (funcoes.ts). */
  funcoes = "";
  creditos = 100_000;
  /** A ElevenLabs não responde a nada. */
  avariada = false;
  segredos = new Map<string, string>();
  webhooks = new Map<string, { url: string; segredo: string; repete: boolean }>();
  agentes = new Map<string, Agente>();
  conversas = new Map<string, Conversa>();
  pedidosElevenLabs: string[] = [];
  /** O que a IA vai responder, por ordem, e o que lhe pediram. */
  guiao: RespostaIA[] = [];
  // deno-lint-ignore no-explicit-any
  pedidosIA: any[] = [];
  #servidor = createServer((req, res) => void this.#atender(req, res).catch((e) => res.destroy(e as Error)));
  #n = 0;

  async abrir(): Promise<string> {
    await new Promise<void>((pronto) => this.#servidor.listen(0, "127.0.0.1", pronto));
    return `http://127.0.0.1:${(this.#servidor.address() as AddressInfo).port}`;
  }
  fechar(): void {
    this.#servidor.closeAllConnections();
    this.#servidor.close();
  }

  /** Um pedido de fora às nossas funções, pelo endereço público. */
  pedir(url: string, opcoes: RequestInit): Promise<Response> {
    if (!url.startsWith(`${PROJETO}/functions/v1/`)) throw new Error(`endereço errado: ${url}`);
    return fetch(url.replace(PROJETO, this.funcoes), opcoes);
  }

  async #atender(req: IncomingMessage, res: ServerResponse): Promise<void> {
    const partes: Buffer[] = [];
    for await (const p of req) partes.push(p as Buffer);
    const corpo = partes.length ? JSON.parse(Buffer.concat(partes).toString()) : {};
    const [, host, ...resto] = req.url!.split("/");
    const pedido = `${req.method} /${resto.join("/")}`;
    const responder = ([status, dados]: [number, unknown]) => void res.writeHead(status, { "Content-Type": "application/json" }).end(status === 204 ? undefined : JSON.stringify(dados));
    if (host === "projeto.exemplo") return responder(await this.#supabase(pedido, req, corpo));
    if (host === "api.elevenlabs.io") {
      this.pedidosElevenLabs.push(pedido.split("?")[0]);
      return responder(this.avariada ? [500, {}] : req.headers["xi-api-key"] === CHAVE_ELEVENLABS ? this.#elevenLabs(pedido, corpo) : [401, {}]);
    }
    if (host === "api.anthropic.com" && pedido.split("?")[0] === "POST /v1/messages" && req.headers.authorization === "Bearer chave-sintetica-da-ia") {
      this.pedidosIA.push(corpo);
      const r = this.guiao.shift();
      if (r) return await responderIA(r, res);
    }
    responder([404, { erro: `não se esperava: ${host} ${pedido}` }]);
  }

  async #supabase(pedido: string, req: IncomingMessage, corpo: Record<string, unknown>): Promise<[number, unknown]> {
    const autorizacao = req.headers.authorization ?? "";
    const servico = autorizacao === `Bearer ${SERVICO}`;
    const id = idDe(autorizacao);
    if (req.headers.apikey !== (servico ? SERVICO : ANON)) return [401, { message: "apikey" }];
    if (pedido === "GET /auth/v1/user") {
      return id ? [200, { id, aud: "authenticated", role: "authenticated", is_anonymous: false, app_metadata: {}, user_metadata: {} }] : [403, { code: 403, error_code: "bad_jwt", msg: "x" }];
    }
    const nome = /^POST \/rest\/v1\/rpc\/(\w+)$/.exec(pedido)?.[1];
    if (!nome) return [404, {}];
    if (!servico && !id) return [401, { code: "PGRST301", message: "x", details: null, hint: null }];
    const r = await rpc(servico ? "service_role" : id!, nome, corpo);
    return r.erro ? [400, { code: r.erro, message: "x", details: null, hint: null }] : [200, r.dados];
  }

  #elevenLabs(pedido: string, corpo: Record<string, unknown>): [number, unknown] {
    const n = String(++this.#n).padStart(4, "0");
    const [verbo, caminho] = pedido.split(" ");
    const id = caminho.split("/").at(-1)!;
    if (pedido === "GET /v1/user/subscription") return [200, { character_count: 100_000 - this.creditos, character_limit: 100_000 }];
    if (pedido === "POST /v1/convai/secrets") {
      this.segredos.set(`secret_sintetico${n}`, corpo.value as string);
      return [200, { type: "stored", secret_id: `secret_sintetico${n}`, name: corpo.name }];
    }
    if (pedido === "POST /v1/workspace/webhooks") {
      const segredo = `wsec_sintetico_do_aviso_${n}`;
      this.webhooks.set(`webhook_sintetico${n}`, { url: (corpo.settings as { webhook_url: string }).webhook_url, segredo, repete: false });
      return [200, { webhook_id: `webhook_sintetico${n}`, webhook_secret: segredo }];
    }
    const webhook = caminho.startsWith("/v1/workspace/webhooks/") ? this.webhooks.get(id) : undefined;
    if (verbo === "PATCH" && webhook) {
      webhook.repete = corpo.retry_enabled === true;
      return [200, { status: "ok" }];
    }
    // Como a deles: uma espera inicial que não seja -1 nem 1 a 300 s recusa a configuração inteira.
    const espera = (corpo as { conversation_config?: { turn?: { initial_wait_time?: number } } }).conversation_config?.turn?.initial_wait_time ?? -1;
    if (espera !== -1 && !(espera >= 1 && espera <= 300)) return [400, { detail: { code: "invalid_parameters", param: "conversation_config.turn.initial_wait_time" } }];
    if (pedido === "POST /v1/convai/agents/create") {
      this.agentes.set(`agent_sintetico${n}`, corpo as unknown as Agente);
      return [200, { agent_id: `agent_sintetico${n}` }];
    }
    if (verbo === "PATCH" && caminho.startsWith("/v1/convai/agents/") && this.agentes.has(id)) {
      this.agentes.set(id, corpo as unknown as Agente);
      return [200, { agent_id: id }];
    }
    const agente = this.agentes.get(/^GET \/v1\/convai\/conversation\/token\?agent_id=(\w+)$/.exec(pedido)?.[1] ?? "");
    if (agente) {
      const conversa = new Conversa(`conv_sintetica${n}`, this, agente);
      this.conversas.set(conversa.id, conversa);
      return [200, { token: `bilhete-sintetico-${n}`, conversation_id: conversa.id }];
    }
    const conversa = caminho.startsWith("/v1/convai/conversations/") ? this.conversas.get(id) : undefined;
    if (conversa && verbo === "GET") return [200, conversa.dados()];
    if (conversa && verbo === "DELETE") {
      this.conversas.delete(id);
      return [204, null];
    }
    return [404, {}];
  }
}
