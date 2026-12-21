// 4.7 Convites para a beta (a quem ainda não se inscreveu). Validação dos formulários e o
// texto da mensagem que o Super Admin envia ele próprio (o servidor volta a validar tudo na
// base de dados). Nada aqui envia e-mails.

import { LOCALES, type Locale } from "../i18n/config.ts";

/** Código do convite: 32 bytes em base64url (43 caracteres), como a base de dados gera. */
export const CODIGO_CONVITE_BETA = /^[A-Za-z0-9_-]{43}$/;

export function codigoConviteBeta(v: unknown): string | null {
  return typeof v === "string" && CODIGO_CONVITE_BETA.test(v) ? v : null;
}

/** O mesmo formato de e-mail que a base de dados aceita. */
const EMAIL = /^[^\s@]{1,64}@[^\s@]{1,190}\.[A-Za-z]{2,24}$/;
const INVISIVEIS = /[\u0000-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/;

export const DIAS_CONVITE = { min: 1, max: 30, omissao: 14 } as const;

export type NovoConvite = { email: string; lingua: Locale; ate: string; dias: number };

/** Formulário do Super Admin: e-mail, língua do convite, último dia de acesso e validade. */
export function lerNovoConvite(dados: FormData): NovoConvite | null {
  const email = String(dados.get("email") ?? "").trim().toLowerCase();
  if (email.length < 6 || email.length > 254 || !EMAIL.test(email) || INVISIVEIS.test(email)) return null;
  const lingua = String(dados.get("lingua") ?? "");
  if (!(LOCALES as readonly string[]).includes(lingua)) return null;
  const diasTexto = String(dados.get("dias") ?? "");
  const dias = Number(diasTexto);
  if (!/^\d{1,2}$/.test(diasTexto) || dias < DIAS_CONVITE.min || dias > DIAS_CONVITE.max) return null;
  const ate = String(dados.get("ate") ?? "");
  const d = new Date(`${ate}T00:00:00Z`);
  if (!/^\d{4}-\d{2}-\d{2}$/.test(ate) || Number.isNaN(d.getTime()) || d.toISOString().slice(0, 10) !== ate) return null;
  return { email, lingua: lingua as Locale, ate, dias };
}

function origem(site: string | undefined): string {
  try {
    if (site) {
      const u = new URL(site);
      if (u.protocol === "https:" || u.hostname === "localhost") return u.origin;
    }
  } catch {
    /* fica o de omissão */
  }
  return "https://lapsmate.vercel.app";
}

/** Link do convite (o código vai no caminho: sobrevive ao "seguinte" do entrar e do registo). */
export function linkConviteBeta(site: string | undefined, lang: Locale, codigo: string): string {
  return new URL(`/${lang}/beta/convite/${codigo}`, origem(site)).toString();
}

/** Troca {chave} pelos valores (só as chaves conhecidas; o resto fica como está). */
export function preencher(modelo: string, valores: Record<string, string>): string {
  return modelo.replace(/\{(\w+)\}/g, (m, k: string) => (Object.hasOwn(valores, k) ? valores[k] : m));
}

/** Link mailto: para o Super Admin abrir a mensagem no seu programa de e-mail (nada é enviado
 *  sem ele carregar em "Enviar" lá). */
export function mailtoConvite(email: string, assunto: string, corpo: string): string {
  return `mailto:${encodeURIComponent(email).replace(/%40/g, "@")}?subject=${encodeURIComponent(assunto)}&body=${encodeURIComponent(corpo)}`;
}

/** Erros da base de dados ao criar → chave do aviso na página do Super Admin. */
const ERROS_CRIAR = new Set(["email", "lingua", "dias", "data", "muitos_hoje", "muitos_abertos", "ja_convidado"]);
export function erroCriarConvite(mensagem: string | undefined): string {
  return mensagem && ERROS_CRIAR.has(mensagem) ? mensagem : "geral";
}

export const ESTADOS_CONVITE = ["valido", "aceite", "outro_email", "usado", "expirado", "invalido"] as const;
export type EstadoConvite = (typeof ESTADOS_CONVITE)[number];
export function estadoConvite(v: unknown): EstadoConvite | null {
  return typeof v === "string" && (ESTADOS_CONVITE as readonly string[]).includes(v) ? (v as EstadoConvite) : null;
}
