// Clips dos melhores momentos (1.14): regras puras da página (testadas em clips.test.ts).

/** A origem do Supabase para o `media-src` da CSP: os clips tocam-se a partir de links
 *  assinados do Storage (validade curta). Só `https://` e só a origem (nunca um caminho);
 *  qualquer outra coisa → nada (o vídeo não toca, mas a CSP não abre). */
export function origemMedia(url: string | undefined): string | null {
  if (!url) return null;
  try {
    const u = new URL(url);
    // http só para o Supabase local de desenvolvimento.
    const local = u.protocol === "http:" && (u.hostname === "127.0.0.1" || u.hostname === "localhost");
    if ((u.protocol !== "https:" && !local) || u.username || u.password) return null;
    return u.origin;
  } catch {
    return null;
  }
}

export const MOMENTOS = ["volta-recorde", "melhor-curva", "desafio-semanal", "ultrapassagem", "chegada"] as const;
export type Momento = (typeof MOMENTOS)[number];

export function eMomento(m: unknown): m is Momento {
  return typeof m === "string" && (MOMENTOS as readonly string[]).includes(m);
}

/** Um UUID (o id de um clip vindo de um formulário): nunca se usa outro texto. */
export function eUuid(s: unknown): s is string {
  return typeof s === "string" && /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(s);
}

/** Caminho do clip no bucket `clips` (o mesmo da base de dados: `clip_caminho`). */
export function caminhoClip(userId: string, id: string): string | null {
  return eUuid(userId) && eUuid(id) ? `${userId}/${id}.mp4` : null;
}

const GB = 1024 ** 3;
const MB = 1024 ** 2;

/** Tamanho legível: "6,5 MB", "1,2 GB" (vírgula ou ponto conforme a língua). */
export function tamanho(bytes: number, loc: string): string {
  const fmt = new Intl.NumberFormat(loc, { maximumFractionDigits: 1 });
  return bytes >= GB ? `${fmt.format(bytes / GB)} GB` : `${fmt.format(Math.max(bytes, 0) / MB)} MB`;
}

/** Parte do espaço usada, 0–100 (inteiro), para a barra. */
export function percentagem(usado: number, limite: number): number {
  if (!(limite > 0)) return 100;
  return Math.min(100, Math.max(0, Math.round((usado / limite) * 100)));
}

/** O espaço que manda: o mais apertado entre o do piloto e o da equipa. */
export function espacoQueManda(e: {
  limite_bytes: number;
  usado_bytes: number;
  equipa_limite_bytes: number | null;
  equipa_usado_bytes: number | null;
}): { usado: number; limite: number; daEquipa: boolean } {
  const proprio = { usado: e.usado_bytes, limite: e.limite_bytes, daEquipa: false };
  if (e.equipa_limite_bytes == null || e.equipa_usado_bytes == null) return proprio;
  const equipa = { usado: e.equipa_usado_bytes, limite: e.equipa_limite_bytes, daEquipa: true };
  const livreP = proprio.limite - proprio.usado;
  const livreE = equipa.limite - equipa.usado;
  return livreE < livreP ? equipa : proprio;
}

/** Reservas sem ficheiro só contam durante 3 h (a mesma janela da base de dados,
 *  `clips_janela_reserva`). Devolve o início dessa janela, para a lista do site. */
export function inicioJanelaReservas(agora: number = Date.now()): string {
  return new Date(agora - 3 * 60 * 60 * 1000).toISOString();
}
