// Ligar a app do PC à conta (passo 2.2, parte 1; PLANO §4.35). Chamada pela app (não pelo
// browser): POST /functions/v1/ligar-app com a chave pública (anon).
//
//   {"acao":"pedir"}                         → {device_code, user_code "ABCD-2345", expira_s, intervalo_s}
//   {"acao":"verificar","device_code":"…"}   → 202 pendente | 429 devagar | 410 expirado |
//                                              200 {estado:"ligado", access_token, refresh_token, expires_in}
//
// O device_code (32 bytes aleatórios) só existe na app; a base de dados guarda o SHA-256.
// O user_code é o que o piloto escreve no site (sessão iniciada) para confirmar.

export interface Sessao {
  access_token: string;
  refresh_token: string;
  expires_in: number;
}

export interface Deps {
  aleatorio(n: number): Uint8Array;
  sha256Hex(s: string): Promise<string>;
  /** false se o código curto já existir; lança LR429 se houver ligações pendentes demais. */
  criar(deviceHash: string, userCode: string): Promise<boolean>;
  levantar(deviceHash: string): Promise<{ estado: string; piloto: string | null }>;
  /** Sessão nova desta conta (sem palavra-passe; só o servidor a cria). */
  sessao(piloto: string): Promise<Sessao | null>;
}

export interface Resposta {
  status: number;
  body: Record<string, unknown>;
}

/** 32 símbolos sem os que se confundem (I, O, 0, 1): 5 bits por símbolo, sem enviesamento. */
export const ALFABETO = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
export const EXPIRA_S = 600;
export const INTERVALO_S = 5;

const hex = (b: Uint8Array) => Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
const erro = (status: number, e: string): Resposta => ({ status, body: { ok: false, erro: e } });

export function codigoCurto(bytes: Uint8Array): string {
  return Array.from(bytes.slice(0, 8), (b) => ALFABETO[b & 31]).join("");
}

export async function handle(body: unknown, deps: Deps): Promise<Resposta> {
  if (!body || typeof body !== "object" || Array.isArray(body)) return erro(400, "pedido inválido");
  const b = body as Record<string, unknown>;

  if (b.acao === "pedir") {
    const device = hex(deps.aleatorio(32));
    const hash = await deps.sha256Hex(device);
    for (let i = 0; i < 3; i++) {
      const code = codigoCurto(deps.aleatorio(8));
      if (await deps.criar(hash, code)) {
        return {
          status: 201,
          body: {
            ok: true,
            device_code: device,
            user_code: `${code.slice(0, 4)}-${code.slice(4)}`,
            expira_s: EXPIRA_S,
            intervalo_s: INTERVALO_S,
          },
        };
      }
    }
    return erro(503, "tenta outra vez");
  }

  if (b.acao === "verificar") {
    if (typeof b.device_code !== "string" || !/^[0-9a-f]{64}$/.test(b.device_code)) {
      return erro(400, "código da app inválido");
    }
    const { estado, piloto } = await deps.levantar(await deps.sha256Hex(b.device_code));
    switch (estado) {
      case "pendente":
        return { status: 202, body: { ok: true, estado } };
      case "devagar":
        return { status: 429, body: { ok: false, estado, intervalo_s: INTERVALO_S } };
      case "ligado": {
        const s = piloto ? await deps.sessao(piloto) : null;
        // A ligação já foi gasta: sem sessão, o piloto tem de ligar outra vez.
        if (!s) return erro(500, "não foi possível ligar; tenta outra vez");
        return {
          status: 200,
          body: { ok: true, estado, access_token: s.access_token, refresh_token: s.refresh_token, expires_in: s.expires_in },
        };
      }
      default:
        return { status: 410, body: { ok: false, estado: "expirado" } };
    }
  }

  return erro(400, "ação desconhecida");
}
