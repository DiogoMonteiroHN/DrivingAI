// Clips dos melhores momentos (passo 1.14; PLANO §4.27): o único caminho para pôr um clip
// no bucket `clips`. O piloto não tem permissão para escrever no bucket; esta função (com
// a chave do servidor) verifica a quota na base de dados, dá um link de envio curto para o
// caminho reservado e, na confirmação, verifica o ficheiro (≤ 10 MB, video/mp4) e apaga-o
// se não cumprir. A lógica está aqui (testada sem Supabase); o resto em index.ts.
//
// Pedidos (POST JSON, com o JWT do piloto):
// - {acao: "reservar", momento, tamanho, duracao_ms, gravado_em} → {id, caminho, url}
// - {acao: "link", id} → {url} (nova tentativa, na primeira hora da reserva)
// - {acao: "confirmar", id} → {ok: true}

export const MAX_CLIP = 10 * 1024 * 1024;
/** Os momentos que a base de dados aceita (`clips_momento_check` e `reservar_clip_servidor`). */
export const MOMENTOS = ["volta-recorde", "melhor-curva", "desafio-semanal", "ultrapassagem", "chegada"] as const;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

export type ErroReserva = "cheio" | "grande" | "dados" | "muitos" | "limite";
export type Confirmacao = "ok" | "clip" | "sem_ficheiro" | "invalido";

export interface Deps {
  /** O piloto da sessão (null sem sessão válida). */
  piloto(): Promise<string | null>;
  reservar(
    user: string,
    r: { momento: string; tamanho: number; duracao_ms: number; gravado_em: string },
  ): Promise<{ id: string; caminho: string } | { erro: ErroReserva }>;
  /** O caminho de uma reserva do piloto que ainda pode receber link (null se não). */
  reservado(user: string, id: string): Promise<string | null>;
  /** Link de envio assinado para o caminho (null se o Storage falhar). */
  linkEnvio(caminho: string): Promise<string | null>;
  confirmar(user: string, id: string): Promise<Confirmacao>;
  /** Apaga o ficheiro do bucket (clip inválido). */
  apagarFicheiro(caminho: string): Promise<boolean>;
  /** Esquece a linha de um clip sem ficheiro. */
  esquecer(user: string, id: string): Promise<boolean>;
}

export interface Resposta {
  status: number;
  body: Record<string, unknown>;
}

const r = (status: number, body: Record<string, unknown>): Resposta => ({ status, body });

/** O caminho de um clip no bucket (o mesmo da base de dados: `clip_caminho`). */
export function caminhoDe(user: string, id: string): string | null {
  return UUID.test(user) && UUID.test(id) ? `${user}/${id}.mp4` : null;
}

function inteiro(v: unknown, min: number, max: number): number | null {
  return typeof v === "number" && Number.isInteger(v) && v >= min && v <= max ? v : null;
}

/** Data RFC 3339 curta e válida (`2026-12-21T14:05:09Z`). */
function data(v: unknown): string | null {
  if (typeof v !== "string" || v.length > 40) return null;
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,6})?(Z|[+-]\d{2}:\d{2})$/.test(v)) return null;
  return Number.isNaN(Date.parse(v)) ? null : v;
}

const ESTADO_RESERVA: Record<ErroReserva, number> = { cheio: 409, grande: 413, dados: 400, muitos: 429, limite: 429 };

export async function handle(body: unknown, d: Deps): Promise<Resposta> {
  if (!body || typeof body !== "object" || Array.isArray(body)) return r(400, { erro: "dados" });
  const b = body as Record<string, unknown>;
  const acao = b.acao;
  if (acao !== "reservar" && acao !== "link" && acao !== "confirmar") return r(400, { erro: "dados" });
  const user = await d.piloto();
  if (!user || !UUID.test(user)) return r(401, { erro: "sessao" });

  if (acao === "reservar") {
    const momento = typeof b.momento === "string" && (MOMENTOS as readonly string[]).includes(b.momento) ? b.momento : null;
    const tamanho = inteiro(b.tamanho, 1, Number.MAX_SAFE_INTEGER);
    const duracao_ms = inteiro(b.duracao_ms, 1, 30_000);
    const gravado_em = data(b.gravado_em);
    if (!momento || tamanho === null || duracao_ms === null || !gravado_em) return r(400, { erro: "dados" });
    if (tamanho > MAX_CLIP) return r(413, { erro: "grande" });
    const res = await d.reservar(user, { momento, tamanho, duracao_ms, gravado_em });
    if ("erro" in res) return r(ESTADO_RESERVA[res.erro], { erro: res.erro });
    if (caminhoDe(user, res.id) !== res.caminho) return r(500, { erro: "servidor" });
    const url = await d.linkEnvio(res.caminho);
    if (!url) return r(503, { erro: "storage" });
    return r(200, { id: res.id, caminho: res.caminho, url });
  }

  const id = typeof b.id === "string" && UUID.test(b.id) ? b.id : null;
  if (!id) return r(400, { erro: "dados" });

  if (acao === "link") {
    const caminho = await d.reservado(user, id);
    if (!caminho || caminho !== caminhoDe(user, id)) return r(410, { erro: "reserva" });
    const url = await d.linkEnvio(caminho);
    if (!url) return r(503, { erro: "storage" });
    return r(200, { url });
  }

  const c = await d.confirmar(user, id);
  switch (c) {
    case "ok":
      return r(200, { ok: true });
    case "clip":
      return r(404, { erro: "clip" });
    case "sem_ficheiro":
      return r(409, { erro: "sem_ficheiro" });
    case "invalido": {
      // Ficheiro grande demais ou de outro tipo: sai do bucket e a linha esquece-se.
      const caminho = caminhoDe(user, id);
      if (caminho && (await d.apagarFicheiro(caminho))) await d.esquecer(user, id);
      return r(422, { erro: "invalido" });
    }
  }
}
