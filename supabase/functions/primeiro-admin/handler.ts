// Primeiro Super Admin (pedido do Diogo, 20/12/2026). Só cria se:
// - o pedido vem de um piloto com sessão e com o 2FA feito nesta sessão (aal2);
// - o código de arranque bate certo com PRIMEIRO_ADMIN_CODIGO (segredo da função, só do
//   Diogo; gerar com `openssl rand -base64 32`, nunca uma frase escolhida à mão; com
//   pelo menos 24 caracteres; apagar depois de usar);
// - ainda não há nenhum Super Admin (a base de dados garante, mesmo com pedidos ao mesmo
//   tempo);
// - não passou de 5 tentativas por hora.

export interface Deps {
  /** O piloto (id) e o nível da sessão, ou null. */
  utilizador(): Promise<{ id: string; aal: string; sessao: string | null } | null>;
  tentativa(user: string): Promise<boolean>;
  /** 'ok' criou; 'existe' já há um Super Admin; 'perfil' a conta ainda não tem perfil. */
  criar(user: string, sessao: string | null): Promise<"ok" | "existe" | "perfil">;
}

export const MIN_CODIGO = 24;

/** Compara sem dar pistas pelo tempo (mesmo trabalho seja qual for a diferença). */
export function iguais(a: string, b: string): boolean {
  const ea = new TextEncoder().encode(a);
  const eb = new TextEncoder().encode(b);
  let d = ea.length ^ eb.length;
  for (let i = 0; i < Math.max(ea.length, eb.length); i++) d |= (ea[i] ?? 0) ^ (eb[i] ?? 0);
  return d === 0;
}

export async function handle(
  body: unknown,
  segredo: string | undefined,
  deps: Deps,
): Promise<{ status: number; json: { ok: boolean; erro?: string } }> {
  if (!segredo || segredo.length < MIN_CODIGO) return { status: 404, json: { ok: false } };
  const u = await deps.utilizador();
  if (!u) return { status: 401, json: { ok: false, erro: "entra primeiro" } };
  if (u.aal !== "aal2") return { status: 403, json: { ok: false, erro: "falta o 2FA" } };
  if (!(await deps.tentativa(u.id))) return { status: 429, json: { ok: false, erro: "tentativas a mais; espera uma hora" } };
  const codigo = (body as { codigo?: unknown } | null)?.codigo;
  if (typeof codigo !== "string" || !iguais(codigo.trim(), segredo)) {
    return { status: 403, json: { ok: false, erro: "código errado" } };
  }
  const r = await deps.criar(u.id, u.sessao);
  if (r === "perfil") return { status: 409, json: { ok: false, erro: "a conta ainda não tem perfil; acaba o registo primeiro" } };
  if (r !== "ok") return { status: 409, json: { ok: false, erro: "já existe um Super Admin" } };
  return { status: 200, json: { ok: true } };
}
