// O cérebro da conversa por voz do debrief (contrato: docs/CHAMADA.md, 2.2). A ElevenLabs chama
// esta função em cada resposta, como se fosse um modelo "Chat Completions" com stream:
//   Authorization: Bearer <segredo do modelo>; x-lapsmate-conversa: <id da conversa>.
// Quem decide o que se faz é a base de dados (turno_chamada): abrir, responder, repetir o que já
// se disse, esperar por uma resposta a meio, despedir… A IA só entra em "responder". Cada frase
// sai para a voz assim que está completa e verificada (chamada-regras.ts); guarda-se a resposta
// antes de a acabar.
//
// Depois de autenticado nunca se responde com 5xx: diz-se uma frase e termina-se a conversa.
// Nos registos só entram códigos de erro e tempos, nunca falas, valores, ids ou segredos.

import type Anthropic from "npm:@anthropic-ai/sdk@1.23.0";
import { lerAte, semEspera } from "../_shared/chamada-elevenlabs.ts";
import { FRASES } from "../_shared/chamada-frases.ts";
import {
  type Bruta,
  chaveDaFala,
  comEtiqueta,
  cortador,
  FERRAMENTAS,
  ficha,
  instrucoes,
  lerPedido,
  mensagens,
  quemFala,
  type Regras,
  verificarDecisao,
  verificarFrase,
} from "../_shared/chamada-regras.ts";
import {
  CABECALHO_CONVERSA,
  CABECALHO_LINGUA,
  CONVERSA_ENSAIO,
  type Decisao,
  ESPERA,
  type FimServidor,
  type Frase,
  ID_CONVERSA,
  LIMITES,
  type Lingua,
  LINGUAS,
  type PedacoChat,
  type ResultadoTurno,
  type TipoTurno,
  type TurnoNovo,
  type Uso,
} from "../_shared/chamada-tipos.ts";
import { iguais } from "../site-servidor/handler.ts";

export interface Deps {
  /** config_chamada_servidor(): o segredo do modelo (null: por configurar) e o modelo da IA. */
  config(): Promise<{ segredo: string | null; modelo: string }>;
  turno(conversa: string, posicao: number, chave: string, piloto: string | null, ouvido: string | null): Promise<ResultadoTurno>;
  /** guardar_turno. Se já não servir (o piloto continuou a falar), a base só conta os tokens.
   *  `ouvidas`: quantas frases saíram, se a ligação fechou a meio; null = todas. */
  guardar(turno: number, tipo: TipoTurno, frases: Frase[], decisoes: Decisao[], uso: Uso, fim: FimServidor | null, ouvidas: number | null): Promise<void>;
  /** Um pedido à Anthropic, com os eventos à medida que chegam. Para quando `sinal` disser. */
  ia(pedido: Anthropic.MessageStreamParams, sinal: AbortSignal): AsyncIterable<Anthropic.MessageStreamEvent>;
  /** EdgeRuntime.waitUntil: acaba o trabalho mesmo que a ElevenLabs feche a ligação. */
  depois(trabalho: Promise<void>): void;
  agora(): number;
  prazos: { semTexto: number; total: number; passo: number; espera: number };
}

/** 7 s sem texto e 15 s no total para a IA; por uma resposta a meio, 8 s, de 250 em 250 ms. */
export const PRAZOS: Deps["prazos"] = { semTexto: 7_000, total: 15_000, passo: 250, espera: 8_000 };

/** Os modelos que respondem sem raciocínio inicial (`between_tools`). Outro qualquer: falha. */
const MODELOS = new Set(["claude-sonnet-5-5"]);

/** O que se vai dizendo. Se a ElevenLabs fechar a ligação, a resposta faz-se na mesma até ao fim:
 *  já ninguém a ouve, mas o pedido repetido recebe-a inteira. */
type Saida = { ditas: Frase[]; enviadas: number; aberta: boolean; dizer(f: Frase): void };

/** O fim da conversa (ferramenta end_call da ElevenLabs); `message` = o que ainda falta dizer. */
type Fim = { reason: FimServidor | "fim"; message?: string } | null;

const SEM_USO: Uso = { entrada: 0, escrita: 0, leitura: 0, saida: 0 };

const erro = (status: number) =>
  new Response('{"ok":false}', { status, headers: { "Content-Type": "application/json" } });

const fixa = (texto: string): Frase => ({ fonte: texto, texto, falado: texto, especialista: null });

const codigo = (e: unknown) => (e as { status?: unknown } | null)?.status ?? (e instanceof Error ? e.name : "erro");

export async function handle(req: Request, d: Deps): Promise<Response> {
  const inicio = d.agora();
  if (req.method !== "POST") return erro(405);
  let config: Awaited<ReturnType<Deps["config"]>>;
  try {
    config = await d.config();
  } catch (e) {
    console.error("chamada-modelo: configuração indisponível", codigo(e));
    return erro(503);
  }
  // O segredo antes do corpo: sem ele não se lê nada.
  const m = /^Bearer (.+)$/.exec(req.headers.get("Authorization") ?? "");
  if (!m || !config.segredo || !(await iguais(m[1], config.segredo))) return erro(401);

  if (Number(req.headers.get("Content-Length") ?? "0") > LIMITES.corpoModelo) return erro(413);
  let corpo: unknown = null;
  try {
    const texto = await lerAte(req, LIMITES.corpoModelo);
    if (texto === null) return erro(413);
    corpo = JSON.parse(texto);
  } catch {
    corpo = null;
  }
  const pedido = lerPedido(corpo);
  if (!pedido) return erro(400);

  const conversa = req.headers.get(CABECALHO_CONVERSA) ?? "";
  const lingua = LINGUAS.find((l) => l === req.headers.get(CABECALHO_LINGUA)) ?? "pt-PT";
  const chave = await chaveDaFala(pedido.piloto);
  const ensaio = conversa === CONVERSA_ENSAIO;
  /** O id do turno na base; 0 enquanto não o há (repetições, fim, base em baixo). */
  let id = 0;
  const turno = async (): Promise<ResultadoTurno> => {
    if (ensaio) return turnoDeEnsaio(lingua, pedido.piloto);
    if (!ID_CONVERSA.test(conversa)) return { acao: "fim", motivo: "desconhecida" };
    const t = await d.turno(conversa, pedido.posicao, chave, pedido.piloto, pedido.ouvido);
    if ("turno" in t) id = t.turno;
    return t;
  };

  const saida: Saida = { ditas: [], enviadas: 0, aberta: true, dizer: () => {} };
  const utf8 = new TextEncoder();
  const corpoResposta = new ReadableStream<Uint8Array>({
    start(c) {
      let primeira = 0;
      const enviar = (dados: string) => c.enqueue(utf8.encode(`data: ${dados}\n\n`));
      const pedaco = (delta: PedacoChat["choices"][0]["delta"], finish_reason: PedacoChat["choices"][0]["finish_reason"] = null) => {
        const role = primeira || finish_reason ? {} : { role: "assistant" as const };
        primeira ||= d.agora();
        const p: PedacoChat = {
          id: `lm-${id}`,
          object: "chat.completion.chunk",
          created: Math.floor(inicio / 1000),
          model: "lapsmate",
          choices: [{ index: 0, delta: { ...role, ...delta }, finish_reason }],
        };
        enviar(JSON.stringify(p));
      };
      saida.dizer = (f) => {
        saida.ditas.push(f);
        if (!saida.aberta) return;
        // O espaço no fim deixa a voz começar já esta frase, sem esperar pela seguinte.
        pedaco({ content: `${comEtiqueta(f.falado, f.especialista)} ` });
        saida.enviadas++;
      };

      const trabalho = async () => {
        let fim: Fim;
        try {
          fim = await responder({ turno, piloto: pedido.piloto, lingua, ensaio, modelo: config.modelo }, d, saida);
        } catch (e) {
          console.error("chamada-modelo: base de dados indisponível", codigo(e));
          fim = { reason: "falhas", message: FRASES[lingua].despedida.falhas };
        }
        if (!saida.aberta) return;
        if (fim) {
          const funcao = { name: "end_call" as const, arguments: JSON.stringify(fim) };
          pedaco({ tool_calls: [{ index: 0, id: `fim-${id}`, type: "function", function: funcao }] });
        }
        const total = d.agora() - inicio;
        console.log(`chamada-modelo: ${primeira ? primeira - inicio : total} ms até à primeira frase, ${total} ms no total`);
        pedaco({}, fim ? "tool_calls" : "stop");
        enviar("[DONE]");
        c.close();
      };
      d.depois(trabalho());
    },
    cancel() {
      saida.aberta = false;
    },
  });
  return new Response(corpoResposta, { headers: { "Content-Type": "text/event-stream", "Cache-Control": "no-store" } });
}

type Contexto = { turno(): Promise<ResultadoTurno>; piloto: string | null; lingua: Lingua; ensaio: boolean; modelo: string };

/** Faz o que a base de dados mandar. As frases saem por `saida`; o que devolve é o fim da
 *  conversa, se for o caso. Só rebenta se `turno` rebentar (base em baixo). */
async function responder(x: Contexto, d: Deps, saida: Saida): Promise<Fim> {
  const { ditas, dizer } = saida;
  let t = await x.turno();
  for (let ms = 0; t.acao === "esperar" && ms < d.prazos.espera && saida.aberta; ms += d.prazos.passo) {
    await new Promise((r) => setTimeout(r, d.prazos.passo));
    t = await x.turno();
  }
  if (t.acao === "esperar") {
    dizer(fixa(FRASES[x.lingua].falha));
    return null;
  }
  if (t.acao === "fim") return { reason: "fim" };
  if (t.acao === "repetir") {
    if (t.fim && t.fim !== "despedida") return comMensagem(t.fim, t.frases);
    t.frases.forEach(dizer);
    return t.fim && { reason: t.fim };
  }

  const frases = FRASES[t.lingua];
  let r: Resposta = { tipo: "fim", decisoes: [], uso: SEM_USO, fim: null };
  if (t.acao === "despedir") r.fim = t.motivo ?? "prazo";
  else if (t.acao === "responder") r = await perguntar(t, x, d, saida);
  else if (t.acao === "abertura") {
    r.tipo = "abertura";
    const corta = cortador();
    // Mais espaço do que uma resposta da IA: o texto é nosso, só se trocam as referências.
    const falar = narrador(t, dizer, 1200);
    falar(corta.juntar(t.abertura));
    falar(corta.fim());
    if (!ditas.length) dizer(fixa(frases.silencio1));
  } else {
    r.tipo = t.acao;
    dizer(fixa(t.acao === "retomar" ? frases.retomar : t.silencios > 1 ? frases.silencio2 : frases.silencio1));
  }
  if (t.avisar_fim && !r.fim) dizer(fixa(frases.minuto));

  const guardadas = r.fim && !ditas.length ? [fixa(frases.despedida[r.fim])] : ditas;
  if (!x.ensaio) {
    try {
      await d.guardar(t.turno, r.tipo, guardadas, r.decisoes, r.uso, r.fim, saida.aberta ? null : saida.enviadas);
    } catch (e) {
      // O piloto já ouviu: a conversa segue, só esta resposta é que falta no histórico.
      console.error("chamada-modelo: resposta por guardar", codigo(e));
    }
  }
  return r.fim && (ditas.length ? { reason: r.fim } : comMensagem(r.fim, guardadas));
}

/** Uma despedida fixa vai com o end_call; a da IA já se disse como as outras frases. */
const comMensagem = (reason: FimServidor, frases: Frase[]): Fim => ({ reason, message: frases.map((f) => f.falado).join(" ") });

const soPalavras = (texto: string) => texto.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();

/** Verifica e diz as frases de uma resposta, até 8 e `maximo` caracteres, cada uma só uma vez. Só
 *  fala um especialista por resposta e, seguidas, só três frases; o resto sai na voz do engenheiro. */
function narrador(r: Regras, dizer: (f: Frase) => void, maximo: number): (brutas: Bruta[]) => void {
  // A frase de espera é só da ElevenLabs: dita pela IA, tirava-se do que o piloto ouviu e a resposta não se reconhecia.
  const ouvidas = new Set(Object.values(ESPERA).map(soPalavras));
  let quem: string | null = null;
  let seguidas = 0;
  let n = 0;
  let caracteres = 0;
  return (brutas) => {
    for (const b of brutas) {
      const e = quemFala(b.etiqueta, r.participantes);
      const dele = e === (quem ?? e) && seguidas < LIMITES.frasesSeguidas;
      for (const f of verificarFrase(dele ? b : { ...b, etiqueta: null }, r)) {
        const palavras = soPalavras(f.texto);
        if (ouvidas.has(palavras)) continue;
        ouvidas.add(palavras);
        quem ??= e;
        seguidas = e ? seguidas + 1 : 0;
        caracteres += f.texto.length;
        if (++n > LIMITES.frasesPorResposta || caracteres > maximo) continue;
        dizer(seguidas > LIMITES.frasesSeguidas ? { ...f, especialista: null } : f);
      }
    }
  };
}

type Resposta = { tipo: TipoTurno; decisoes: Decisao[]; uso: Uso; fim: FimServidor | null };

/** Pergunta à IA e vai dizendo as frases. Uma falha antes de se dizer alguma coisa dá a frase de
 *  falha (à segunda, a despedida); depois disso, a resposta fica por ali. */
async function perguntar(t: TurnoNovo, x: Contexto, d: Deps, { ditas, dizer }: Saida): Promise<Resposta> {
  const frases = FRASES[t.lingua];
  const uso = { ...SEM_USO };
  const corta = cortador();
  const falar = narrador(t, dizer, LIMITES.caracteresPorResposta);
  const ferramentas = new Map<number, { nome: string; json: string }>();
  let texto = "";
  let recebidos = 0;
  let paragem: string | null = null;

  const prazo = new AbortController();
  const parar = () => prazo.abort();
  const total = setTimeout(parar, d.prazos.total);
  let semTexto = setTimeout(parar, d.prazos.semTexto);
  try {
    if (!MODELOS.has(x.modelo)) throw new TypeError("modelo desconhecido");
    const pedido: Anthropic.MessageStreamParams = {
      model: x.modelo,
      max_tokens: LIMITES.tokensPorResposta,
      thinking: { type: "between_tools" },
      system: [
        { type: "text", text: instrucoes(t.lingua, t.participantes) },
        { type: "text", text: ficha(t.valores, t.notas), cache_control: { type: "ephemeral" } },
      ],
      tools: FERRAMENTAS,
      messages: mensagens(t.historico, x.piloto ?? ""),
    };
    for await (const e of d.ia(pedido, prazo.signal)) {
      if (e.type === "message_start") {
        uso.entrada = e.message.usage.input_tokens;
        uso.escrita = e.message.usage.cache_creation_input_tokens ?? 0;
        uso.leitura = e.message.usage.cache_read_input_tokens ?? 0;
        uso.saida = e.message.usage.output_tokens;
      } else if (e.type === "content_block_start" && e.content_block.type === "tool_use") {
        // Acabou o texto: a última frase não espera pelo resto da ferramenta.
        falar(corta.fim());
        ferramentas.set(e.index, { nome: e.content_block.name, json: "" });
      } else if (e.type === "content_block_delta") {
        clearTimeout(semTexto);
        semTexto = setTimeout(parar, d.prazos.semTexto);
        if (e.delta.type === "text_delta") {
          texto += e.delta.text;
          recebidos += e.delta.text.length;
          falar(corta.juntar(e.delta.text));
        } else if (e.delta.type === "input_json_delta") {
          const f = ferramentas.get(e.index);
          if (f) f.json += e.delta.partial_json;
          recebidos += e.delta.partial_json.length;
        }
      } else if (e.type === "message_delta") {
        paragem = e.delta.stop_reason;
        uso.saida = e.usage.output_tokens;
      }
    }
  } catch (e) {
    console.error("chamada-modelo: a IA falhou", prazo.signal.aborted ? "prazo" : codigo(e));
  } finally {
    clearTimeout(total);
    clearTimeout(semTexto);
  }
  // Sem a conta final da API, estima-se por cima: um token por cada 3 caracteres recebidos.
  if (paragem === null) uso.saida = Math.max(uso.saida, Math.ceil(recebidos / 3));
  const r: Resposta = { tipo: "resposta", decisoes: [], uso, fim: null };
  const falhou = (): Resposta => {
    if (t.falhas > 0) return { ...r, tipo: "fim", fim: "falhas" };
    dizer(fixa(frases.falha));
    return { ...r, tipo: "falha" };
  };

  if (paragem === null || paragem === "refusal") {
    if (ditas.length) return r;
    if (paragem) console.error("chamada-modelo: a IA recusou");
    return falhou();
  }
  // Uma frase cortada pelo limite de tokens só se diz se não houver mais nada.
  if (paragem !== "max_tokens" || !ditas.length) falar(corta.fim());

  for (const f of paragem === "tool_use" ? ferramentas.values() : []) {
    // Se acabou a perguntar, não se despediu: o piloto ainda vai responder.
    if (f.nome === "terminar_conversa" && !/\?["'”’»)]*$/.test(ditas.at(-1)?.texto ?? "")) r.fim = "despedida";
    if (f.nome !== "registar_decisao" || r.decisoes.length >= LIMITES.decisoesPorResposta) continue;
    let entrada: unknown = null;
    try {
      entrada = JSON.parse(f.json);
    } catch { /* cai a decisão */ }
    const falas = [...t.historico.map((h) => h.piloto), x.piloto].filter((p) => p !== null).slice(-3);
    const decisao = verificarDecisao(entrada, t, falas);
    if (decisao && !r.decisoes.some((x) => x.tipo === decisao.tipo && x.texto === decisao.texto)) r.decisoes.push(decisao);
  }
  if (ditas.length || r.fim) return r;
  if (r.decisoes.length) dizer(fixa(frases.registado));
  else if (semEspera(texto).trim() || ferramentas.size) dizer(fixa(frases.sem_numero));
  else return falhou();
  return r;
}

/** O ensaio de texto do Super Admin: dados SINTÉTICOS (inventados), sem tocar na base. */
function turnoDeEnsaio(lingua: Lingua, piloto: string | null): TurnoNovo {
  return {
    acao: piloto === null ? "abertura" : "responder",
    turno: 0,
    ordem: 1,
    motivo: null,
    lingua,
    resta_s: 600,
    avisar_fim: false,
    falhas: 0,
    silencios: 0,
    participantes: ["pneus", "estratega"],
    valores: [
      { ref: "melhor_volta", texto: "O teu melhor tempo foi 1:31,4, na volta 7.", especialista: null },
      { ref: "onde_ganhar", texto: "Onde costumas perder mais é na curva 4, 0,2 s por volta.", especialista: "performance" },
      {
        ref: "curva_4_ganhar",
        texto: "Quando a curva 4 te sai melhor, levas mais 5 km/h no ponto mais lento e vais a fundo 9 m mais cedo.",
        especialista: "performance",
      },
      { ref: "desgaste_medios", texto: "Os médios gastam-se 2,1% por volta.", especialista: "pneus" },
      { ref: "paragem", texto: "Paraste nas boxes entre as voltas 6 e 7 e trocaste os médios pelos duros.", especialista: "estratega" },
      { ref: "corrida_resumo", texto: "Fizeste 12 voltas com uma paragem, no fim da volta 6.", especialista: null },
      { ref: "corrida_incidentes", texto: "Tiveste 1 contacto e nenhuma penalização.", especialista: null },
      {
        ref: "corrida_partes",
        texto: "Depois da paragem a tua volta típica foi 0,4 s mais rápida do que antes, já com pneus novos e menos combustível.",
        especialista: null,
      },
      {
        ref: "combustivel_partida",
        texto: "Para uma corrida igual chegavam 21 kg à partida em vez de 25, com uma volta de margem.",
        especialista: "energia",
      },
      { ref: "combustivel_partida_nome", texto: "21 kg de combustível", especialista: null },
      { ref: "melhor_volta_nome", texto: "tua volta de 1:31,4", especialista: null },
      { ref: "curva_4_nome", texto: "curva 4", especialista: null },
    ],
    // Com a forma das notas que o site escreve (web/src/lib/prioridades.ts).
    notas: [
      "Dados de ensaio, inventados. Pista seca. A temperatura dos travões e a posição não ficaram gravadas.",
      "Summary: corrida_incidentes.",
      "Went well: corrida_partes.",
      "Only if they ask: corrida_resumo.",
      "Priorities:",
      "1. Driving: onde_ganhar, then curva_4_ganhar. The time is measured. Next time: the ONE thing in their favour on their quickest runs there, a few laps in a row.",
      "2. Fuel at the start: combustivel_partida. How much time it is worth was not measured: say so if asked. Next time: start with combustivel_partida_nome, and put it in the decision too.",
      "When all have been said: ask which one they take to the next session, naming them (never how many), or suggest a programme.",
      "Setup in this game: on the wheel, on-throttle differential (down if the rear steps out on the throttle) and brake bias; in the garage, the rest.",
    ].join("\n"),
    abertura: "Olá. [[melhor_volta]] [[onde_ganhar]] Pegamos por aí?",
    historico: [],
  };
}
