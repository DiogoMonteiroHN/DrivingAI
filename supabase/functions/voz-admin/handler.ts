// Super Admin: escolher a voz da ElevenLabs de cada língua (PLANO §6, regra da voz). Lista
// as vozes da conta e gera uma amostra curta para comparar com a voz gravada. Só o Super
// Admin com 2FA (is_super_admin, verificado com o JWT dele); a chave só existe no servidor.

export interface VozInfo {
  id: string;
  nome: string;
  etiquetas: string;
}

export interface Deps {
  /** O pedido vem do Super Admin com 2FA? */
  superAdmin(): Promise<boolean>;
  listar(): Promise<VozInfo[]>;
  amostra(voz: string, texto: string): Promise<Uint8Array>;
}

export type Resposta =
  | { status: number; json: unknown }
  | { status: number; som: Uint8Array };

const VOZ = /^[A-Za-z0-9]{8,64}$/;
export const MAX_AMOSTRA = 300;

export async function handle(body: unknown, deps: Deps): Promise<Resposta> {
  if (!(await deps.superAdmin())) return { status: 404, json: { ok: false } };
  if (typeof body !== "object" || body === null) return { status: 400, json: { ok: false, erro: "pedido inválido" } };
  const { acao, voz, texto } = body as { acao?: unknown; voz?: unknown; texto?: unknown };
  if (acao === "vozes") return { status: 200, json: { ok: true, vozes: await deps.listar() } };
  if (acao === "amostra") {
    if (typeof voz !== "string" || !VOZ.test(voz)) return { status: 400, json: { ok: false, erro: "voz inválida" } };
    if (typeof texto !== "string") return { status: 400, json: { ok: false, erro: "texto inválido" } };
    // deno-lint-ignore no-control-regex
    const t = texto.replace(/[\u0000-\u001f\u007f]/g, " ").replace(/\s+/g, " ").trim();
    if (t.length < 1 || t.length > MAX_AMOSTRA) return { status: 400, json: { ok: false, erro: "texto inválido" } };
    return { status: 200, som: await deps.amostra(voz, t) };
  }
  return { status: 400, json: { ok: false, erro: "ação desconhecida" } };
}

/** O que interessa de cada voz da resposta da ElevenLabs (o resto fica de fora). */
export function vozesDe(resposta: unknown): VozInfo[] {
  const lista = (resposta as { voices?: unknown })?.voices;
  if (!Array.isArray(lista)) return [];
  return lista
    .map((v) => {
      const o = v as { voice_id?: unknown; name?: unknown; labels?: unknown };
      if (typeof o.voice_id !== "string" || !VOZ.test(o.voice_id)) return null;
      const nome = typeof o.name === "string" ? o.name.slice(0, 100) : o.voice_id;
      const labels = o.labels && typeof o.labels === "object" ? Object.values(o.labels as Record<string, unknown>) : [];
      const etiquetas = labels.filter((x) => typeof x === "string").join(", ").slice(0, 200);
      return { id: o.voice_id, nome, etiquetas };
    })
    .filter((v): v is VozInfo => v !== null)
    .slice(0, 500);
}
