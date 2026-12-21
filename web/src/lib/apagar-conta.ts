// Apagar a conta (RGPD): o servidor do site chama a função `apagar-conta` do Supabase com o
// JWT do piloto (apagar-conta-pedido.ts). Tudo o que apaga acontece lá (Stripe, equipas,
// Storage, Auth); aqui só o que a página precisa de saber, sem rede (testado em Node).

/** O mesmo limite que a função: entrou há menos de 15 minutos. */
export const SESSAO_RECENTE_MS = 15 * 60 * 1000;

/** Corpo do JWT (sem verificar: só para mostrar a página; a função verifica a sério). */
export function corpoJwt(token: string | null | undefined): Record<string, unknown> {
  try {
    const p = (token ?? "").split(".")[1] ?? "";
    const v = JSON.parse(Buffer.from(p.replace(/-/g, "+").replace(/_/g, "/"), "base64").toString("utf8"));
    return v && typeof v === "object" ? v : {};
  } catch {
    return {};
  }
}

/** Os mesmos da função: só entradas contam (o `totp` não). */
const METODOS_ENTRADA = new Set(["otp", "magiclink", "password", "oauth", "email/signup", "sso/saml", "invite", "recovery"]);

/** Entrou há pouco (o método de entrada mais recente do `amr`; datas no futuro não contam). */
export function sessaoRecente(amr: unknown, agora: number): boolean {
  if (!Array.isArray(amr)) return false;
  let t = 0;
  for (const x of amr) {
    if (!METODOS_ENTRADA.has(String((x as Record<string, unknown> | null)?.method))) continue;
    const v = (x as Record<string, unknown> | null)?.timestamp;
    if (typeof v === "number" && Number.isFinite(v)) t = Math.max(t, v * 1000);
  }
  return t > 0 && t <= agora + 60_000 && agora - t <= SESSAO_RECENTE_MS;
}

export type RespostaApagar = { status: number; corpo: Record<string, unknown> | null };

/** Erros que a página sabe explicar. */
export const ERROS_APAGAR = ["confirmacao", "reentrar", "dois_passos", "pagamentos", "stripe", "ficheiros", "muitas", "sessao", "falhou"] as const;

export function erroApagar(r: RespostaApagar): (typeof ERROS_APAGAR)[number] {
  const e = typeof r.corpo?.erro === "string" ? r.corpo.erro : "";
  const conhecido = ERROS_APAGAR.find((x) => x === e);
  if (conhecido) return conhecido;
  if (r.status === 401) return "sessao";
  return "falhou";
}
