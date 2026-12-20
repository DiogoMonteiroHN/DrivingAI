// Morada no registo, sem custos (PLANO §4.21; passo 2.7).
//
// - Código postal: formato de cada país aberto (UE-27 + Brasil), normalizado.
// - Brasil: o CEP preenche rua, bairro, cidade e estado pela ViaCEP (pública, gratuita).
// - UE: confirmação no Photon (geocodificação aberta, sobre o OpenStreetMap) de que o
//   código postal existe nesse país e é da localidade indicada (cidade, localidade ou
//   freguesia do resultado).
//
// Corre no servidor (funções do Supabase, Deno). A rede é injetada (`fetch`) para os
// testes; cada pedido tem tempo limite e resposta limitada, e o que vem de fora é tratado
// como dados (validado campo a campo). Se o serviço não responder, a morada fica por
// validar (`fonte = 'manual'`), nunca se bloqueia o registo por isso.
// ⚠️ ViaCEP e Photon públicos têm limites de uso justos: em volume, cache local / instância
// própria (decisão do PLANO).

export type Fetcher = (
  url: string,
  init?: { signal?: AbortSignal; headers?: Record<string, string> },
) => Promise<{ ok: boolean; status: number; text(): Promise<string> }>;

const TIMEOUT_MS = 4000;
const MAX_BODY = 200_000;
const MAX_FIELD = 160;

/** Formatos de código postal por país: [regex sobre o texto limpo, formato final]. */
const POSTAL: Record<string, { re: RegExp; fmt: (m: RegExpExecArray) => string }> = {
  PT: { re: /^(\d{4})[- ]?(\d{3})$/, fmt: (m) => `${m[1]}-${m[2]}` },
  BR: { re: /^(\d{5})[- ]?(\d{3})$/, fmt: (m) => `${m[1]}-${m[2]}` },
  ES: { re: /^((?:0[1-9]|[1-4]\d|5[0-2])\d{3})$/, fmt: (m) => m[1] },
  AT: { re: /^(\d{4})$/, fmt: (m) => m[1] },
  BE: { re: /^(\d{4})$/, fmt: (m) => m[1] },
  BG: { re: /^(\d{4})$/, fmt: (m) => m[1] },
  CY: { re: /^(\d{4})$/, fmt: (m) => m[1] },
  CZ: { re: /^(\d{3}) ?(\d{2})$/, fmt: (m) => `${m[1]} ${m[2]}` },
  DE: { re: /^(\d{5})$/, fmt: (m) => m[1] },
  DK: { re: /^(\d{4})$/, fmt: (m) => m[1] },
  EE: { re: /^(\d{5})$/, fmt: (m) => m[1] },
  FI: { re: /^(\d{5})$/, fmt: (m) => m[1] },
  FR: { re: /^(\d{5})$/, fmt: (m) => m[1] },
  GR: { re: /^(\d{3}) ?(\d{2})$/, fmt: (m) => `${m[1]} ${m[2]}` },
  HR: { re: /^(\d{5})$/, fmt: (m) => m[1] },
  HU: { re: /^(\d{4})$/, fmt: (m) => m[1] },
  IE: { re: /^([AC-FHKNPRTV-Y]\d{2}|D6W) ?([0-9AC-FHKNPRTV-Y]{4})$/, fmt: (m) => `${m[1]} ${m[2]}` },
  IT: { re: /^(\d{5})$/, fmt: (m) => m[1] },
  LT: { re: /^(\d{5})$/, fmt: (m) => `LT-${m[1]}` },
  LU: { re: /^(\d{4})$/, fmt: (m) => `L-${m[1]}` },
  LV: { re: /^(\d{4})$/, fmt: (m) => `LV-${m[1]}` },
  MT: { re: /^([A-Z]{3}) ?(\d{4})$/, fmt: (m) => `${m[1]} ${m[2]}` },
  NL: { re: /^([1-9]\d{3}) ?([A-Z]{2})$/, fmt: (m) => `${m[1]} ${m[2]}` },
  PL: { re: /^(\d{2})[- ]?(\d{3})$/, fmt: (m) => `${m[1]}-${m[2]}` },
  RO: { re: /^(\d{6})$/, fmt: (m) => m[1] },
  SE: { re: /^(\d{3}) ?(\d{2})$/, fmt: (m) => `${m[1]} ${m[2]}` },
  SI: { re: /^(\d{4})$/, fmt: (m) => m[1] },
  SK: { re: /^(\d{3}) ?(\d{2})$/, fmt: (m) => `${m[1]} ${m[2]}` },
};

export const SUPPORTED_COUNTRIES = Object.keys(POSTAL);

/** Prefixos antigos de uma letra usados no correio (ex.: "D-10115", "L-1009"). */
const LEGACY: Record<string, string> = { AT: "A", BE: "B", DE: "D", ES: "E", FR: "F", IT: "I", LU: "L", PT: "P" };

/** Código postal no formato do país, ou `null` se não for válido. */
export function normalizePostal(country: unknown, raw: unknown): string | null {
  if (typeof country !== "string" || typeof raw !== "string" || raw.length > 20) return null;
  const rule = POSTAL[country.toUpperCase()];
  if (!rule) return null;
  const cc = country.toUpperCase();
  let clean = raw.toUpperCase().trim().replace(/\s+/g, " ").replace(/[\u2010-\u2015\u2212]/g, "-");
  // Prefixo do país antes do número ("FI-00100", "LT 01100", "D-10115"); não na Irlanda e
  // em Malta, onde as letras fazem parte do código.
  if (cc !== "IE" && cc !== "MT") {
    const prefixes = [cc, LEGACY[cc]].filter(Boolean).join("|");
    clean = clean.replace(new RegExp(`^(?:${prefixes})[- ]?(?=\\d)`), "");
  }
  const m = rule.re.exec(clean);
  return m ? rule.fmt(m) : null;
}

/** Texto de fora: só se for texto curto, sem caracteres de controlo. */
function field(v: unknown): string | undefined {
  if (typeof v !== "string") return undefined;
  const t = v.replace(/[\u0000-\u001f\u007f]/g, "").trim();
  return t && t.length <= MAX_FIELD ? t : undefined;
}

async function getJson(fetcher: Fetcher, url: string): Promise<unknown> {
  const ctl = new AbortController();
  let timer: ReturnType<typeof setTimeout> | undefined;
  // O tempo limite vale mesmo que quem faz o pedido ignore o sinal.
  const timeout = new Promise<never>((_, rej) => {
    timer = setTimeout(() => {
      ctl.abort();
      rej(new Error("tempo esgotado"));
    }, TIMEOUT_MS);
  });
  try {
    const r = await Promise.race([
      fetcher(url, { signal: ctl.signal, headers: { "User-Agent": "LapsMate/0.1 (registo)" } }),
      timeout,
    ]);
    if (!r.ok) return null;
    const body = await Promise.race([r.text(), timeout]);
    if (body.length > MAX_BODY) return null;
    return JSON.parse(body);
  } catch {
    return null; // rede, tempo esgotado ou JSON estragado: fica por validar
  } finally {
    clearTimeout(timer);
  }
}

export interface CepResult {
  cep: string;
  rua?: string;
  bairro?: string;
  localidade?: string;
  /** Estado (UF), 2 letras. */
  regiao?: string;
}

/** Brasil: rua, bairro, cidade e estado a partir do CEP (ViaCEP). "nao_existe" se a
 *  ViaCEP disser que não existe; `null` se o serviço não responder. */
export async function lookupCep(fetcher: Fetcher, raw: unknown): Promise<CepResult | "nao_existe" | null> {
  const cep = normalizePostal("BR", raw);
  if (!cep) return "nao_existe";
  const j = await getJson(fetcher, `https://viacep.com.br/ws/${cep.replace("-", "")}/json/`);
  if (!j || typeof j !== "object") return null;
  if ((j as Record<string, unknown>).erro !== undefined) return "nao_existe";
  const o = j as Record<string, unknown>;
  const uf = field(o.uf);
  return {
    cep,
    rua: field(o.logradouro),
    bairro: field(o.bairro),
    localidade: field(o.localidade),
    regiao: uf && /^[A-Z]{2}$/.test(uf) ? uf : undefined,
  };
}

export interface AddressInput {
  pais: unknown;
  codigo_postal: unknown;
  localidade: unknown;
  /** Estado/distrito (no Brasil compara-se com a UF do CEP). */
  regiao?: unknown;
}

/** Estados do Brasil: UF → nome (para aceitar "SP" ou "São Paulo"). */
const UF: Record<string, string> = {
  AC: "Acre", AL: "Alagoas", AP: "Amapá", AM: "Amazonas", BA: "Bahia", CE: "Ceará",
  DF: "Distrito Federal", ES: "Espírito Santo", GO: "Goiás", MA: "Maranhão",
  MT: "Mato Grosso", MS: "Mato Grosso do Sul", MG: "Minas Gerais", PA: "Pará",
  PB: "Paraíba", PR: "Paraná", PE: "Pernambuco", PI: "Piauí", RJ: "Rio de Janeiro",
  RN: "Rio Grande do Norte", RS: "Rio Grande do Sul", RO: "Rondônia", RR: "Roraima",
  SC: "Santa Catarina", SP: "São Paulo", SE: "Sergipe", TO: "Tocantins",
};

export interface AddressCheck {
  ok: boolean;
  codigo_postal?: string;
  /** "photon"/"viacep" se confirmada por um serviço; "manual" se ficou por confirmar. */
  fonte: "photon" | "viacep" | "manual";
  motivo?: string;
}

const fold = (s: string) =>
  s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();

/** Confirma país + código postal (+ localidade, quando o serviço a devolve). */
export async function checkAddress(fetcher: Fetcher, a: AddressInput): Promise<AddressCheck> {
  const pais = typeof a.pais === "string" ? a.pais.toUpperCase() : "";
  if (!POSTAL[pais]) return { ok: false, fonte: "manual", motivo: "país não disponível" };
  const cp = normalizePostal(pais, a.codigo_postal);
  if (!cp) return { ok: false, fonte: "manual", motivo: "código postal com formato errado" };
  const loc = field(a.localidade);
  if (!loc) return { ok: false, fonte: "manual", motivo: "localidade em falta" };

  if (pais === "BR") {
    const c = await lookupCep(fetcher, cp);
    if (c === "nao_existe") return { ok: false, codigo_postal: cp, fonte: "manual", motivo: "este CEP não existe" };
    if (!c || !c.localidade) return { ok: true, codigo_postal: cp, fonte: "manual", motivo: "CEP por confirmar" };
    const same = fold(c.localidade) === fold(loc);
    // O estado escrito tem de ser o do CEP (UF ou nome); senão fica por confirmar.
    const reg = field(a.regiao);
    if (same && c.regiao && reg) {
      const ok = fold(reg) === fold(c.regiao) || fold(reg) === fold(UF[c.regiao] ?? "");
      if (!ok) return { ok: true, codigo_postal: cp, fonte: "manual", motivo: `o CEP é do estado ${c.regiao}` };
    }
    return same
      ? { ok: true, codigo_postal: cp, fonte: "viacep" }
      : { ok: false, codigo_postal: cp, fonte: "manual", motivo: `o CEP é de ${c.localidade ?? "outra cidade"}` };
  }

  const q = encodeURIComponent(`${cp} ${loc}`);
  const j = await getJson(fetcher, `https://photon.komoot.io/api/?q=${q}&limit=5`);
  const feats = j && typeof j === "object" && Array.isArray((j as Record<string, unknown>).features)
    ? ((j as Record<string, unknown>).features as unknown[]).slice(0, 5)
    : null;
  if (!feats) return { ok: true, codigo_postal: cp, fonte: "manual", motivo: "morada por confirmar" };
  const match = feats.some((f) => {
    const p = f && typeof f === "object" ? (f as Record<string, unknown>).properties : null;
    if (!p || typeof p !== "object") return false;
    const props = p as Record<string, unknown>;
    const cc = field(props.countrycode)?.toUpperCase();
    // A localidade escrita tem de ser a do resultado (não basta o código postal existir).
    const places = [props.city, props.locality, props.district, props.osm_value === "postcode" ? undefined : props.name]
      .map(field)
      .filter((x): x is string => x !== undefined)
      .map(fold);
    if (!places.includes(fold(loc))) return false;
    // Um resultado que é o próprio código postal traz-o em "name" (osm_value "postcode").
    const pc = field(props.postcode) ?? (props.osm_value === "postcode" ? field(props.name) : undefined);
    return cc === pais && pc !== undefined && normalizePostal(pais, pc) === cp;
  });
  return match
    ? { ok: true, codigo_postal: cp, fonte: "photon" }
    : { ok: true, codigo_postal: cp, fonte: "manual", motivo: "morada por confirmar" };
}
