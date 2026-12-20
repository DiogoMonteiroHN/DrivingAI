// Confirmação online dos números fiscais de EMPRESAS, sem custos (PLANO §4.21):
// - VIES (Comissão Europeia): número de IVA intracomunitário válido + nome e morada.
// - BrasilAPI (dados públicos da Receita Federal): CNPJ, razão social e situação.
//
// Corre no servidor (Deno), depois da validação offline de fiscal.ts. A rede é injetada
// para os testes; tempo limite e resposta limitada. "indisponivel" (serviço em baixo ou
// ocupado) nunca é tratado como inválido: a fatura espera ou o número fica por confirmar.
// Privacidade: a BrasilAPI devolve também os sócios (nomes, idades): NUNCA se guardam —
// só razão social, situação, município e UF.

export type Fetcher = (
  url: string,
  init?: { signal?: AbortSignal; headers?: Record<string, string> },
) => Promise<{ ok: boolean; status: number; text(): Promise<string> }>;

const TIMEOUT_MS = 6000;
const MAX_BODY = 300_000;
const MAX_FIELD = 200;

/** Países da UE no VIES (a Grécia é "EL"). */
const VIES_COUNTRIES = new Set([
  "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "EL", "ES", "FI", "FR", "HR", "HU", "IE",
  "IT", "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
]);

async function get(fetcher: Fetcher, url: string): Promise<{ status: number; json: unknown } | null> {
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
      fetcher(url, {
        signal: ctl.signal,
        // Sem User-Agent a BrasilAPI responde "Forbidden".
        headers: { "User-Agent": "LapsMate/0.1 (faturacao)", Accept: "application/json" },
      }),
      timeout,
    ]);
    const body = await Promise.race([r.text(), timeout]);
    if (body.length > MAX_BODY) return null;
    let json: unknown = null;
    try {
      json = JSON.parse(body);
    } catch {
      json = null;
    }
    return { status: r.status, json };
  } catch {
    return null;
  } finally {
    clearTimeout(timer);
  }
}

function field(v: unknown): string | undefined {
  if (typeof v !== "string") return undefined;
  const t = v.replace(/[\u0000-\u001f\u007f]/g, " ").replace(/\s+/g, " ").trim();
  return t && t !== "---" && t.length <= MAX_FIELD ? t : undefined;
}

/** "inativo": o número existe mas a empresa não está ativa (CNPJ baixado, suspenso…). */
export type OnlineState = "valido" | "invalido" | "inativo" | "indisponivel";

export interface ViesResult {
  estado: OnlineState;
  nome?: string;
  morada?: string;
}

/** VIES: confirma um número de IVA da UE. `pais` em ISO (GR passa a EL). */
export async function checkVies(fetcher: Fetcher, pais: unknown, numero: unknown): Promise<ViesResult> {
  if (typeof pais !== "string" || typeof numero !== "string") return { estado: "invalido" };
  let cc = pais.toUpperCase();
  if (cc === "GR") cc = "EL";
  // O país vem do pedido: confirmar primeiro que é um dos conhecidos (nunca montar uma
  // expressão regular com ele).
  if (!VIES_COUNTRIES.has(cc)) return { estado: "invalido" };
  let n = numero.toUpperCase().replace(/[\s.\-]/g, "");
  const prefixes = cc === "EL" ? ["EL", "GR"] : [cc];
  const p = prefixes.find((x) => n.startsWith(x));
  // Em França a chave de 2 letras pode ser "FR": só se tira o prefixo se sobrarem 11.
  if (p && !(cc === "FR" && n.length === 11)) n = n.slice(p.length);
  if (!/^[A-Z0-9+*]{2,12}$/.test(n)) return { estado: "invalido" };
  // Números irlandeses antigos com "+": o VIES descodifica-o mal; não se consegue confirmar.
  if (n.includes("+")) return { estado: "indisponivel" };
  const r = await get(
    fetcher,
    `https://ec.europa.eu/taxation_customs/vies/rest-api/ms/${cc}/vat/${encodeURIComponent(n)}`,
  );
  if (!r || r.status >= 500 || !r.json || typeof r.json !== "object") return { estado: "indisponivel" };
  const o = r.json as Record<string, unknown>;
  if (o.isValid === true) return { estado: "valido", nome: field(o.name), morada: field(o.address) };
  // Só "INVALID" é inválido; o resto (MS_UNAVAILABLE, TIMEOUT, MS_MAX_CONCURRENT_REQ…) é
  // o serviço do país em baixo ou ocupado.
  return { estado: o.userError === "INVALID" || o.userError === "INVALID_INPUT" ? "invalido" : "indisponivel" };
}

export interface CnpjResult {
  estado: OnlineState;
  /** ATIVA, BAIXADA, SUSPENSA, INAPTA, NULA (Receita Federal). */
  situacao?: string;
  razao_social?: string;
  municipio?: string;
  uf?: string;
}

/** BrasilAPI: CNPJ na Receita Federal (só 14 dígitos; o alfanumérico quando a BrasilAPI o
 *  suportar — ⚠️ confirmar). "valido" = existe e está ATIVA. */
export async function checkCnpj(fetcher: Fetcher, cnpj: unknown): Promise<CnpjResult> {
  if (typeof cnpj !== "string") return { estado: "invalido" };
  const n = cnpj.replace(/[\s.\-/]/g, "");
  if (!/^\d{14}$/.test(n)) return { estado: "invalido" };
  const r = await get(fetcher, `https://brasilapi.com.br/api/cnpj/v1/${n}`);
  if (!r || r.status >= 500 || r.status === 429 || r.status === 403) return { estado: "indisponivel" };
  if (r.status === 400 || r.status === 404) return { estado: "invalido" };
  if (!r.json || typeof r.json !== "object") return { estado: "indisponivel" };
  const o = r.json as Record<string, unknown>;
  const situacao = field(o.descricao_situacao_cadastral)?.toUpperCase();
  // Resposta sem situação: não prova nada (não é "inválido").
  if (!situacao) return { estado: "indisponivel" };
  const uf = field(o.uf);
  // Só estes campos saem daqui (nunca os sócios, e-mails ou telefones).
  return {
    estado: situacao === "ATIVA" ? "valido" : "inativo",
    situacao,
    razao_social: field(o.razao_social),
    municipio: field(o.municipio),
    uf: uf && /^[A-Z]{2}$/.test(uf) ? uf : undefined,
  };
}
