/** Validação dos dados da empresa (Super Admin), igual à da base de dados, campo a campo.
 *  Sem Supabase nem rede (testado com node --test). */

export const CAMPOS_FORM = ["nome", "nif", "morada", "email", "email_privacidade", "ral", "telefone"] as const;
export type CampoForm = (typeof CAMPOS_FORM)[number];
export const MAX_CAMPO: Record<CampoForm, number> = { nome: 160, nif: 40, morada: 300, email: 254, email_privacidade: 254, ral: 300, telefone: 26 };
/** Vazio, ou só algarismos e espaços, com + opcional (ex.: +351 912 345 678). */
const TELEFONE = /^(\+?[0-9][0-9 ]{7,24})?$/;
/** O mesmo e-mail que a base de dados aceita (TLD com letras, dígitos ou hífen: punycode). */
export const EMAIL = /^[^@\s]{1,64}@[^@\s.]+(\.[^@\s.]+)*\.[a-z0-9-]{2,63}$/;

// deno-lint-ignore no-control-regex
const INVISIVEIS = /[\u0000-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/g;

/** Limpa (caracteres invisíveis e de controlo passam a espaço; e-mails em minúsculas) e
 *  devolve o primeiro campo inválido, se houver. */
export function validarEmpresa(entrada: Record<string, unknown>): { valores: Record<CampoForm, string>; erro: CampoForm | null } {
  const valores = {} as Record<CampoForm, string>;
  let erro: CampoForm | null = null;
  for (const k of CAMPOS_FORM) {
    let v = String(entrada[k] ?? "").replace(INVISIVEIS, " ").replace(/\s+/g, " ").trim();
    if (k === "email" || k === "email_privacidade") v = v.toLowerCase();
    valores[k] = v;
    const mau = v.length > MAX_CAMPO[k] || ((k === "email" || k === "email_privacidade") && v !== "" && !EMAIL.test(v))
      || (k === "telefone" && !TELEFONE.test(v));
    if (mau && erro === null) erro = k;
  }
  return { valores, erro };
}
