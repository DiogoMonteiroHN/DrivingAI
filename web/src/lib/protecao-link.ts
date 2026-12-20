// Proteção do envio do link (entrar e criar conta): CAPTCHA (Cloudflare Turnstile) e limites
// por IP e por e-mail. Sem dependências do Next, para se testar com o node.
//
// Ambiente (só do servidor, lido em execução; nunca no repositório):
//   TURNSTILE_SITE_KEY  chave pública do widget (Cloudflare → Turnstile). A chave secreta fica
//                       no Supabase (Auth → Attack Protection → CAPTCHA): é o Auth que confere
//                       o token, também quando alguém chama a API do Auth diretamente.
//   IP_HASH_SECRET      segredo aleatório para o HMAC do IP e do e-mail nos limites.
// Em produção os dois são obrigatórios: sem eles o envio recusa-se com "indisponível", em vez
// de ficar aberto sem proteção. Produção = VERCEL_ENV=production, ou (fora da Vercel, sem
// VERCEL_ENV) NODE_ENV=production. Só nos previews da Vercel, em `next dev`, ou com
// PROTECAO_LINK=desligada (testes locais com `next start`) o que faltar é saltado, com aviso.
// Fora da Vercel é preciso um proxy que reescreva o x-forwarded-for (senão o IP é falsificável).

import { createHmac } from "node:crypto";

type Ambiente = Record<string, string | undefined>;

export type Protecao = {
  /** Chave pública do Turnstile, ou null (sem CAPTCHA). */
  chaveSite: string | null;
  /** Segredo dos limites, ou null (sem limites). */
  segredoLimites: string | null;
  /** Produção: CAPTCHA e limites obrigatórios (falhar fechado). */
  obrigatoria: boolean;
  /** Falta algo obrigatório: recusar o envio. */
  indisponivel: boolean;
};

export function protecao(env: Ambiente = process.env): Protecao {
  const chave = (env.TURNSTILE_SITE_KEY ?? "").trim();
  const segredo = env.IP_HASH_SECRET ?? "";
  const chaveSite = /^[0-9A-Za-z_-]{8,100}$/.test(chave) ? chave : null;
  // Um segredo curto deixa adivinhar os hashes dos e-mails: no mínimo 32 caracteres.
  const segredoLimites = segredo.length >= 32 ? segredo : null;
  const obrigatoria = env.VERCEL_ENV
    ? env.VERCEL_ENV === "production"
    : env.NODE_ENV === "production" && env.PROTECAO_LINK !== "desligada";
  return { chaveSite, segredoLimites, obrigatoria, indisponivel: obrigatoria && (!chaveSite || !segredoLimites) };
}

type Cabecalhos = { get(nome: string): string | null };

/** IP do cliente. Na Vercel, x-real-ip é escrito pela própria Vercel (o que o cliente mande
 *  é substituído). Fora dela, o ÚLTIMO endereço do x-forwarded-for (o do proxy mais próximo;
 *  os primeiros podem vir do cliente). IPv6 conta pelo prefixo /64 (uma casa tem milhões). */
export function ipDoPedido(h: Cabecalhos, env: Ambiente = process.env): string {
  const bruto = env.VERCEL
    ? h.get("x-real-ip") ?? h.get("x-vercel-forwarded-for") ?? ""
    : (h.get("x-forwarded-for") ?? "").split(",").at(-1) ?? "";
  const ip = bruto.split(",")[0].trim().toLowerCase();
  if (!ip || ip.length > 64 || !/^[0-9a-f.:]+$/.test(ip)) return "sem-ip";
  const mapeado = /^::ffff:(\d{1,3}(?:\.\d{1,3}){3})$/.exec(ip);
  if (mapeado) return mapeado[1];
  if (!ip.includes(":")) return ip;
  const [a, b = ""] = ip.split("::");
  const esq = a ? a.split(":") : [], dir = b ? b.split(":") : [];
  const grupos = [...esq, ...Array(Math.max(0, 8 - esq.length - dir.length)).fill("0"), ...dir];
  return grupos.slice(0, 4).map((g) => g.replace(/^0+(?=.)/, "")).join(":") + "::/64";
}

/** HMAC-SHA-256 (64 hex) com sal diário: o que fica na base de dados não se liga a uma pessoa
 *  nem de um dia para o outro. `tipo` separa os IPs dos e-mails. */
export function chaveLimite(tipo: "ip" | "par" | "email", valor: string, segredo: string,
  dia = new Date().toISOString().slice(0, 10)): string {
  return createHmac("sha256", segredo).update(`${tipo}|${dia}|${valor}`).digest("hex");
}

/** E-mail para os limites (só para a chave; o link vai para o e-mail escrito): sem a etiqueta
 *  depois do "+" e, no Gmail, sem pontos, para `rui+1@` e `r.ui@gmail.com` contarem como um. */
export function emailParaLimite(email: string): string {
  const [local, dominio = ""] = email.trim().toLowerCase().split(/@(?=[^@]*$)/);
  let l = local.split("+")[0] || local;
  let d = dominio;
  if (d === "gmail.com" || d === "googlemail.com") {
    l = l.replace(/\./g, "");
    d = "gmail.com";
  }
  return `${l}@${d}`;
}

/** Token do widget (campo `cf-turnstile-response`): só formato; quem o confere é o Auth. */
export function tokenCaptcha(v: unknown): string | null {
  return typeof v === "string" && v.length >= 10 && v.length <= 4096 && /^[\x21-\x7e]+$/.test(v) ? v : null;
}
