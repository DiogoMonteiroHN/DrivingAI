// SÓ PARA OS TESTES PONTA A PONTA: a ElevenLabs e a IA a fingir, em 127.0.0.1. É a "nuvem" do ensaio
// do servidor (supabase/tests/ensaio_chamada/nuvem.ts), com três diferenças: o Supabase e as funções
// são os do e2e, a porta é fixa (as funções e o site arrancam antes dela) e também responde ao
// debrief escrito do site (a mesma API, sem ser aos bocados).
// Chaves, ids e respostas INVENTADOS. Nada sai da máquina.

import http from "node:http";
import { CHAVE_ELEVENLABS, Nuvem } from "../../supabase/tests/ensaio_chamada/nuvem.ts";

export { CHAVE_ELEVENLABS };
/** A chave da IA que o site tem no ambiente (scripts/e2e.sh); é a que a nuvem do ensaio aceita. */
const CHAVE_IA_SITE = "chave-sintetica-da-ia";
/** A que se escreve no Super Admin, com a forma que a página exige (em pedaços: não é uma chave). */
export const CHAVE_IA_PAINEL = ["sk", "ant", "sintetica".repeat(3)].join("-");

class NuvemLocal extends Nuvem {
  /** Os pedidos do debrief escrito, e o que lhes responder ({ resposta, decisoes }), por ordem. */
  escritos = [];
  guiaoEscrito = [];
  /** Pedidos que nem o ensaio nem isto conhecem: têm de ficar a zero. */
  estranhos = [];
  #base;
  #frente;

  constructor(base) {
    super();
    this.#base = base;
  }

  /** O que a ElevenLabs pede às nossas funções: só pelo endereço público do Supabase do e2e. */
  pedir(url, opcoes) {
    if (!url.startsWith(`${this.#base}/functions/v1/`)) throw new Error(`endereço errado: ${url}`);
    return fetch(url, opcoes);
  }

  async abrirEm(porta) {
    const dentro = await this.abrir();
    this.#frente = http.createServer((req, res) => {
      this.#atender(dentro, req, res).catch(() => res.destroy());
    });
    await new Promise((pronto, falhou) => this.#frente.once("error", falhou).listen(porta, "127.0.0.1", pronto));
  }

  fecharTudo() {
    this.#frente?.closeAllConnections();
    this.#frente?.close();
    this.fechar();
  }

  async #atender(dentro, req, res) {
    const partes = [];
    for await (const p of req) partes.push(p);
    const corpo = Buffer.concat(partes);
    const ia = req.url.startsWith("/api.anthropic.com/");
    let autorizacao = req.headers.authorization;
    if (ia && autorizacao === `Bearer ${CHAVE_IA_PAINEL}`) autorizacao = `Bearer ${CHAVE_IA_SITE}`;
    if (ia && autorizacao === `Bearer ${CHAVE_IA_SITE}`) {
      const pedido = JSON.parse(corpo.toString());
      if (!pedido.stream) return this.#escrito(pedido, res);
    }
    // O resto é com a nuvem do ensaio. Uma resposta aos bocados passa aos bocados.
    const p = http.request(dentro + req.url, { method: req.method, headers: { ...req.headers, ...(autorizacao ? { authorization: autorizacao } : {}) } }, (r) => {
      if (r.statusCode === 404) this.estranhos.push(`${req.method} ${req.url.split("?")[0]}`);
      res.writeHead(r.statusCode, r.headers);
      r.pipe(res);
    });
    p.on("error", () => res.destroy());
    // O outro lado largou o pedido: a nuvem também o sabe.
    res.on("close", () => p.destroy());
    p.end(corpo);
  }

  #escrito(pedido, res) {
    this.escritos.push(pedido);
    const r = this.guiaoEscrito.shift();
    if (!r) return void res.writeHead(529, { "Content-Type": "application/json" }).end('{"type":"error","error":{"type":"overloaded_error","message":"x"}}');
    res.writeHead(200, { "Content-Type": "application/json" }).end(JSON.stringify({
      id: "msg_sintetica", type: "message", role: "assistant", model: pedido.model, stop_reason: "end_turn", stop_sequence: null,
      content: [{ type: "text", text: JSON.stringify(r) }], usage: { input_tokens: 1, output_tokens: 1 },
    }));
  }
}

/** `base`: o Supabase do e2e (https://localhost:porta). */
export async function abrirNuvem(porta, base) {
  const nuvem = new NuvemLocal(base);
  await nuvem.abrirEm(porta);
  return nuvem;
}
