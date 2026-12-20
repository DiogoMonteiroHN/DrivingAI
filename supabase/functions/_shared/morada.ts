// Morada no registo, sem custos (PLANO §4.21; passo 2.7).
//
// - Código postal: formato de cada país aberto (UE-27 + Brasil), normalizado.
// - Brasil: o CEP preenche rua, bairro, cidade e estado pela ViaCEP (pública, gratuita).
// - UE: confirmação no Photon (geocodificação aberta, sobre o OpenStreetMap) de que o
//   código postal existe nesse país e na localidade indicada.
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
  PT: { re: /^(\d{4})-?(\d{3})$/, fmt: (m) => `${m[1]}-${m[2]}` },
  BR: { re: /^(\d{5})-?(\d{3})$/, fmt: (m) => `${m[1]}-${m[2]}` },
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
  LT: { re: /^(?:LT-?)?(\d{5})$/, fmt: (m) => `LT-${m[1]}` },
  LU: { re: /^(?:L-?)?(\d{4})$/, fmt: (m) => `L-${m[1]}` },
  LV: { re: /^(?:LV-?)?(\d{4})$/, fmt: (m) => `LV-${m[1]}` },
  MT: { re: /^([A-Z]{3}) ?(\d{4})$/, fmt: (m) => `${m[1]} ${m[2]}` },
  NL: { re: /^([1-9]\d{3}) ?([A-Z]{2})$/, fmt: (m) => `${m[1]} ${m[2]}` },
  PL: { re: /^(\d{2})-?(\d{3})$/, fmt: (m) => `${m[1]}-${m[2]}` },
  RO: { re: /^(\d{6})$/, fmt: (m) => m[1] },
  SE: { re: /^(\d{3}) ?(\d{2})$/, fmt: (m) => `${m[1]} ${m[2]}` },
  SI: { re: /^(?:SI-?)?(\d{4})$/, fmt: (m) => m[1] },
  SK: { re: /^(\d{3}) ?(\d{2})$/, fmt: (m) => `${m[1]} ${m[2]}` },
};

export const SUPPORTED_COUNTRIES = Object.keys(POSTAL);

/** Código postal no formato do país, ou `null` se não for válido. */
export function normalizePostal(country: unknown, raw: unknown): string | null {
  if (typeof country !== "string" || typeof raw !== "string" || raw.length > 20) return null;
  const rule = POSTAL[country.toUpperCase()];
  if (!rule) return null;
  const clean = raw.toUpperCase().trim().replace(/\s+/g, " ");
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
  const timer = setTimeout(() => ctl.abort(), TIMEOUT_MS);
  try {
    const r = await fetcher(url, {
      signal: ctl.signal,
      headers: { "User-Agent": "LapsMate/0.1 (registo)" },
    });
    if (!r.ok) return null;
    const body = await r.text();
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

/** Brasil: rua, bairro, cidade e estado a partir do CEP (ViaCEP). `null` se não existir
 *  ou o serviço não responder. */
export async function lookupCep(fetcher: Fetcher, raw: unknown): Promise<CepResult | null> {
  const cep = normalizePostal("BR", raw);
  if (!cep) return null;
  const j = await getJson(fetcher, `https://viacep.com.br/ws/${cep.replace("-", "")}/json/`);
  if (!j || typeof j !== "object" || (j as Record<string, unknown>).erro !== undefined) return null;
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
}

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
    if (!c) return { ok: true, codigo_postal: cp, fonte: "manual", motivo: "CEP por confirmar" };
    const same = c.localidade && fold(c.localidade) === fold(loc);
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
    // Um resultado que é o próprio código postal traz-o em "name" (osm_value "postcode").
    const pc = field(props.postcode) ?? (props.osm_value === "postcode" ? field(props.name) : undefined);
    return cc === pais && pc !== undefined && normalizePostal(pais, pc) === cp;
  });
  return match
    ? { ok: true, codigo_postal: cp, fonte: "photon" }
    : { ok: true, codigo_postal: cp, fonte: "manual", motivo: "morada por confirmar" };
}
