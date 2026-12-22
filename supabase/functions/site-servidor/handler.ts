// Pedidos que só o servidor do site (Vercel) faz e que não podem ficar abertos à chave anon
// (auditoria de 21/12, docs/auditoria/2026-12-21-producao.md):
//
// - "config-debrief": a chave da Anthropic e o modelo do debrief (config_debrief_servidor,
//   que também exige o código do servidor do debrief, DEBRIEF_SERVIDOR_TOKEN);
// - "limite-link": os contadores do envio do link de entrada (limite_link);
// - "link-enviado": o Auth aceitou o envio, conta para o e-mail (limite_link_enviado);
// - "registar-2fa": o site criou este desafio do segundo passo (registar_2fa);
// - "marcar-2fa": o site verificou o segundo passo desta sessão (marcar_2fa).
//
// O site prova que é o servidor com o segredo partilhado SITE_SERVIDOR_TOKEN (na Vercel e
// nos segredos das funções; nunca no browser). A função chama a base de dados com a service
// role; depois da migração 20261220024300 o anon deixa de as poder chamar diretamente.
// Toda a lógica está aqui (testada sem Supabase); index.ts só liga ao Deno e à base de dados.

export interface Deps {
  /** O segredo partilhado configurado na função (null se não estiver posto). */
  segredo: string | null;
  /** config_debrief_servidor(p_token): objeto ou null (código errado). */
  configDebrief(token: string): Promise<unknown>;
  /** limite_link(...): true = dentro do limite. */
  limiteLink(ipHash: string, parHash: string, emailHash: string): Promise<boolean>;
  /** limite_link_enviado(...): o Auth aceitou o pedido; conta para o e-mail. */
  linkEnviado(emailHash: string): Promise<void>;
  /** registar_2fa(...): true = o desafio ficou registado como do site. */
  registar2fa(user: string, desafio: string): Promise<boolean>;
  /** marcar_2fa(...): true = a sessão ficou marcada. */
  marcar2fa(user: string, session: string, desafio: string): Promise<boolean>;
}

export interface Resposta {
  status: number;
  body: Record<string, unknown>;
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const HEX64 = /^[0-9a-f]{64}$/;
/** O segredo partilhado tem de ter pelo menos 32 caracteres (gerado com openssl rand). */
export const SEGREDO_MINIMO = 32;
/** Corpo maior do que isto não se lê (os pedidos legítimos têm ~250 bytes). */
export const MAX_BYTES = 2_000;

/** Compara dois textos sem que o tempo diga onde diferem (compara os SHA-256). */
export async function iguais(a: string, b: string): Promise<boolean> {
  const enc = new TextEncoder();
  const [ha, hb] = await Promise.all([
    crypto.subtle.digest("SHA-256", enc.encode(a)),
    crypto.subtle.digest("SHA-256", enc.encode(b)),
  ]);
  const x = new Uint8Array(ha);
  const y = new Uint8Array(hb);
  let dif = 0;
  for (let i = 0; i < x.length; i++) dif |= x[i] ^ y[i];
  return dif === 0;
}

/** Método e segredo, antes de ler o corpo: null = pode seguir; senão a resposta de recusa.
 *  `autorizacao` é o cabeçalho Authorization ("Bearer <segredo>"). */
export async function verificar(metodo: string, autorizacao: string | null, segredo: string | null): Promise<Resposta | null> {
  if (metodo !== "POST") return { status: 405, body: { ok: false, erro: "método não permitido" } };
  if (!segredo || segredo.length < SEGREDO_MINIMO) {
    console.error("site-servidor: falta SITE_SERVIDOR_TOKEN (ou é curto demais)");
    return { status: 503, body: { ok: false, erro: "serviço por configurar" } };
  }
  const m = /^Bearer (.+)$/.exec(autorizacao ?? "");
  if (!m || !(await iguais(m[1], segredo))) return { status: 401, body: { ok: false, erro: "não autorizado" } };
  return null;
}

/** Trata um pedido já lido (volta a verificar o método e o segredo). */
export async function handle(metodo: string, autorizacao: string | null, corpo: unknown, d: Deps): Promise<Resposta> {
  const recusa = await verificar(metodo, autorizacao, d.segredo);
  if (recusa) return recusa;

  if (typeof corpo !== "object" || corpo === null || Array.isArray(corpo)) {
    return { status: 400, body: { ok: false, erro: "pedido inválido" } };
  }
  const c = corpo as Record<string, unknown>;
  if (c.acao === "config-debrief") {
    if (typeof c.token !== "string" || !HEX64.test(c.token)) return { status: 400, body: { ok: false, erro: "pedido inválido" } };
    const dados = await d.configDebrief(c.token);
    return { status: 200, body: { ok: true, dados: dados ?? null } };
  }
  if (c.acao === "limite-link") {
    const { ip_hash, par_hash, email_hash } = c;
    if (![ip_hash, par_hash, email_hash].every((h) => typeof h === "string" && HEX64.test(h))) {
      return { status: 400, body: { ok: false, erro: "pedido inválido" } };
    }
    const dentro = await d.limiteLink(ip_hash as string, par_hash as string, email_hash as string);
    return { status: 200, body: { ok: true, dentro } };
  }
  if (c.acao === "link-enviado") {
    if (typeof c.email_hash !== "string" || !HEX64.test(c.email_hash)) return { status: 400, body: { ok: false, erro: "pedido inválido" } };
    await d.linkEnviado(c.email_hash);
    return { status: 200, body: { ok: true } };
  }
  if (c.acao === "registar-2fa") {
    const { user, desafio } = c;
    if (![user, desafio].every((x) => typeof x === "string" && UUID.test(x))) {
      return { status: 400, body: { ok: false, erro: "pedido inválido" } };
    }
    return { status: 200, body: { ok: true, registado: await d.registar2fa(user as string, desafio as string) } };
  }
  if (c.acao === "marcar-2fa") {
    const { user, session, desafio } = c;
    if (![user, session, desafio].every((x) => typeof x === "string" && UUID.test(x))) {
      return { status: 400, body: { ok: false, erro: "pedido inválido" } };
    }
    return { status: 200, body: { ok: true, marcada: await d.marcar2fa(user as string, session as string, desafio as string) } };
  }
  return { status: 400, body: { ok: false, erro: "ação desconhecida" } };
}
