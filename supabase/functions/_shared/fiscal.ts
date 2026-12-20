// Validação dos números fiscais, sem custos, com as fórmulas públicas (PLANO §4.21).
// Corre no servidor (funções do Supabase, Deno) antes de guardar `billing_details` e de
// emitir uma fatura; nunca só no browser. Sem dependências e sem rede: a confirmação no
// VIES (empresas na UE) e na BrasilAPI (CNPJ) é um passo à parte.

export type FiscalType = "NIF" | "NIF-ES" | "CPF" | "CNPJ";

export interface FiscalResult {
  ok: boolean;
  tipo: FiscalType;
  /** Número sem pontos, traços, espaços nem prefixo do país (como se guarda). */
  numero: string;
  /** Pessoa singular ou empresa/entidade (quando o número o diz). */
  entidade?: "pessoa" | "empresa" | "estado" | "outro";
  motivo?: string;
}

const MAX_INPUT = 40;

/** Tira espaços, pontos, traços e barras; maiúsculas; tira o prefixo do país (PT, ES). */
export function normalize(raw: unknown, prefix?: string): string {
  // Vem de um pedido (JSON): pode nem ser texto. Só ASCII (evita letras "parecidas").
  if (typeof raw !== "string" || !/^[\x20-\x7E]*$/.test(raw.slice(0, MAX_INPUT))) return "";
  let s = raw.slice(0, MAX_INPUT).toUpperCase().replace(/[\s.\-/]/g, "");
  if (prefix && s.startsWith(prefix)) s = s.slice(prefix.length);
  return s;
}

const fail = (tipo: FiscalType, numero: string, motivo: string): FiscalResult => ({
  ok: false,
  tipo,
  numero,
  motivo,
});

/** Portugal: 9 dígitos, primeiro dígito válido e dígito de controlo (módulo 11). */
export function validateNifPT(raw: unknown): FiscalResult {
  const n = normalize(raw, "PT");
  if (!/^[0-9]{9}$/.test(n)) return fail("NIF", n, "tem de ter 9 algarismos");
  const two = n.slice(0, 2);
  let entidade: FiscalResult["entidade"];
  if ("123".includes(n[0]) || two === "45") entidade = "pessoa";
  else if (n[0] === "5") entidade = "empresa";
  else if (n[0] === "6") entidade = "estado";
  // 8 (empresário em nome individual) já não se atribui; 78 é a atribuição oficiosa
  // a não residentes (reembolso do IVA).
  else if (["70", "71", "72", "74", "75", "77", "78", "79", "90", "91", "98", "99"].some((p) => n.startsWith(p)))
    entidade = "outro";
  else return fail("NIF", n, "começa por um algarismo que não existe");
  let sum = 0;
  for (let i = 0; i < 8; i++) sum += Number(n[i]) * (9 - i);
  const r = sum % 11;
  const check = r < 2 ? 0 : 11 - r;
  if (check !== Number(n[8])) return fail("NIF", n, "o dígito de controlo não bate certo");
  return { ok: true, tipo: "NIF", numero: n, entidade };
}

const DNI_LETTERS = "TRWAGMYFPDXBNJZSQVHLCKE";

/** Espanha: DNI (8 dígitos + letra), NIE (X/Y/Z + 7 dígitos + letra) ou CIF (empresas). */
export function validateNifES(raw: unknown): FiscalResult {
  const n = normalize(raw, "ES");
  const dni = /^([0-9]{8})([A-Z])$/.exec(n);
  if (dni) {
    const ok = DNI_LETTERS[Number(dni[1]) % 23] === dni[2];
    return ok
      ? { ok, tipo: "NIF-ES", numero: n, entidade: "pessoa" }
      : fail("NIF-ES", n, "a letra do DNI não bate certo");
  }
  // NIF K (menores), L (residentes no estrangeiro), M (estrangeiros sem NIE): a letra do
  // DNI sobre os 7 algarismos.
  const klm = /^([KLM])([0-9]{7})([A-Z])$/.exec(n);
  if (klm) {
    const ok = DNI_LETTERS[Number(klm[2]) % 23] === klm[3];
    return ok
      ? { ok, tipo: "NIF-ES", numero: n, entidade: "pessoa" }
      : fail("NIF-ES", n, "a letra do NIF não bate certo");
  }
  const nie = /^([XYZ])([0-9]{7})([A-Z])$/.exec(n);
  if (nie) {
    const num = Number(String("XYZ".indexOf(nie[1])) + nie[2]);
    const ok = DNI_LETTERS[num % 23] === nie[3];
    return ok
      ? { ok, tipo: "NIF-ES", numero: n, entidade: "pessoa" }
      : fail("NIF-ES", n, "a letra do NIE não bate certo");
  }
  const cif = /^([ABCDEFGHJNPQRSUVW])([0-9]{7})([0-9A-J])$/.exec(n);
  // Tipos que levam sempre letra (Orden EHA/451/2008): N, P, Q, R, S, W.
  if (cif) {
    const d = cif[2];
    let sum = 0;
    for (let i = 0; i < 7; i++) {
      const v = Number(d[i]);
      if (i % 2 === 0) {
        const x = v * 2;
        sum += Math.floor(x / 10) + (x % 10);
      } else sum += v;
    }
    const digit = (10 - (sum % 10)) % 10;
    const letter = "JABCDEFGHI"[digit];
    const kind = cif[1];
    const control = cif[3];
    // Tipos que levam sempre letra, sempre algarismo ou qualquer um.
    const wantsLetter = "NPQRSW".includes(kind) || d.startsWith("00");
    const wantsDigit = "ABEH".includes(kind);
    const ok =
      (control === letter && !wantsDigit) || (control === String(digit) && !wantsLetter);
    return ok
      ? { ok, tipo: "NIF-ES", numero: n, entidade: "empresa" }
      : fail("NIF-ES", n, "o controlo do CIF não bate certo");
  }
  return fail("NIF-ES", n, "formato desconhecido (DNI, NIE ou CIF)");
}

/** Brasil: CPF (11 dígitos, dois dígitos de controlo). */
export function validateCPF(raw: unknown): FiscalResult {
  const n = normalize(raw);
  if (!/^[0-9]{11}$/.test(n)) return fail("CPF", n, "tem de ter 11 algarismos");
  if (/^(\d)\1{10}$/.test(n)) return fail("CPF", n, "número inválido");
  const dv = (len: number) => {
    let sum = 0;
    for (let i = 0; i < len; i++) sum += Number(n[i]) * (len + 1 - i);
    const r = (sum * 10) % 11;
    return r === 10 ? 0 : r;
  };
  if (dv(9) !== Number(n[9]) || dv(10) !== Number(n[10]))
    return fail("CPF", n, "os dígitos de controlo não batem certo");
  return { ok: true, tipo: "CPF", numero: n, entidade: "pessoa" };
}

/**
 * Brasil: CNPJ (14 posições, dois dígitos de controlo). Aceita o CNPJ alfanumérico
 * (letras nas 12 primeiras posições, valor = código ASCII − 48), em vigor desde julho de
 * 2026 segundo a Receita Federal (⚠️ confirmar a regra final ao integrar a BrasilAPI).
 */
export function validateCNPJ(raw: unknown): FiscalResult {
  const n = normalize(raw);
  if (!/^[0-9A-Z]{12}[0-9]{2}$/.test(n)) return fail("CNPJ", n, "tem de ter 14 posições");
  if (/^(\d)\1{13}$/.test(n)) return fail("CNPJ", n, "número inválido");
  const val = (c: string) => c.charCodeAt(0) - 48;
  const dv = (len: number) => {
    let sum = 0;
    let w = len - 7; // pesos 2..9 da direita para a esquerda
    for (let i = 0; i < len; i++) {
      sum += val(n[i]) * w;
      w = w === 2 ? 9 : w - 1;
    }
    const r = sum % 11;
    return r < 2 ? 0 : 11 - r;
  };
  if (dv(12) !== Number(n[12]) || dv(13) !== Number(n[13]))
    return fail("CNPJ", n, "os dígitos de controlo não batem certo");
  return { ok: true, tipo: "CNPJ", numero: n, entidade: "empresa" };
}

export function validateFiscal(tipo: FiscalType, raw: unknown): FiscalResult {
  switch (tipo) {
    case "NIF":
      return validateNifPT(raw);
    case "NIF-ES":
      return validateNifES(raw);
    case "CPF":
      return validateCPF(raw);
    case "CNPJ":
      return validateCNPJ(raw);
    default:
      // Tipo desconhecido (pedido hostil, ou IVA-UE: esse confirma-se no VIES).
      return { ok: false, tipo, numero: "", motivo: "tipo de número desconhecido" };
  }
}
