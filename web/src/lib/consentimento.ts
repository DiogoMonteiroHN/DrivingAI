// 4.2 Cookies e pixels: nenhum pixel de publicidade ou de medição carrega sem consentimento
// explícito. Desligados por omissão: só existem se o Diogo puser os ids nas variáveis de
// ambiente (META_PIXEL_ID, GOOGLE_TAG_ID, TIKTOK_PIXEL_ID); sem ids, não há banner nem pixels.
// Lógica sem Next para poder ser testada em Node.

export const COOKIE_CONSENTIMENTO = "lapsmate-consentimento";
/** Muda quando mudarem as finalidades: a escolha antiga deixa de valer. Os fornecedores
 *  aceites ficam guardados no próprio cookie: se entrar um pixel novo, volta a perguntar-se. */
export const VERSAO_CONSENTIMENTO = 2;
/** A escolha vale 6 meses; depois volta a perguntar-se. */
export const VALIDADE_CONSENTIMENTO_S = 60 * 60 * 24 * 182;

export type Escolha = "aceito" | "recusado";
export type IdsPixeis = { meta: string | null; google: string | null; tiktok: string | null };

/** Chaves dos pixels ativos ("meta", "google", "tiktok"). */
export function chavesAtivas(ids: IdsPixeis): string[] {
  return (["meta", "google", "tiktok"] as const).filter((k) => ids[k] !== null);
}

/** Valor do cookie: "2:recusado" ou "2:aceito:google,meta". Ao aceitar, guardam-se só os
 *  fornecedores que estavam ativos E que o banner mostrou (`mostrados`, do formulário): um
 *  deploy entre ver e clicar não junta um pixel que a pessoa não viu. */
export function valorConsentimento(e: Escolha, ids: IdsPixeis, mostrados?: string): string {
  if (e !== "aceito") return `${VERSAO_CONSENTIMENTO}:recusado`;
  const vistos = mostrados === undefined ? null : new Set(mostrados.split(","));
  const chaves = chavesAtivas(ids).filter((k) => vistos === null || vistos.has(k));
  return `${VERSAO_CONSENTIMENTO}:aceito:${chaves.sort().join(",")}`;
}

/** Escolha guardada. "aceito" só vale se todos os pixels ativos agora estavam aceites; um
 *  fornecedor novo (ou outra versão) = ainda não escolheu, e o banner volta a aparecer. */
export function lerConsentimento(v: string | undefined | null, ids: IdsPixeis): Escolha | null {
  if (v === `${VERSAO_CONSENTIMENTO}:recusado`) return "recusado";
  const m = typeof v === "string" ? /^(\d+):aceito:([a-z,]{0,40})$/.exec(v) : null;
  if (!m || Number(m[1]) !== VERSAO_CONSENTIMENTO) return null;
  const aceites = new Set(m[2].split(",").filter(Boolean));
  return chavesAtivas(ids).every((k) => aceites.has(k)) ? "aceito" : null;
}

/** Ids dos pixels a partir do ambiente; um id com forma errada fica desligado. */
export function idsPixeis(env: (k: string) => string | undefined): IdsPixeis {
  const meta = env("META_PIXEL_ID")?.trim() ?? "";
  const google = env("GOOGLE_TAG_ID")?.trim() ?? "";
  const tiktok = env("TIKTOK_PIXEL_ID")?.trim() ?? "";
  return {
    meta: /^\d{5,20}$/.test(meta) ? meta : null,
    // G-… (estatística) ou AW-… (anúncios do Google).
    google: /^(G|AW)-[A-Z0-9]{4,20}$/.test(google) ? google : null,
    // Código do pixel do TikTok: letras maiúsculas e algarismos.
    tiktok: /^[A-Z0-9]{15,30}$/.test(tiktok) ? tiktok : null,
  };
}

/** Lê as duas variáveis pelo nome, com o servidor a correr (no proxy e no layout). Na Vercel,
 *  mudar uma variável só vale depois de um novo deploy. */
export function idsDoAmbiente(): IdsPixeis {
  const v: Record<string, string | undefined> = {
    META_PIXEL_ID: process.env.META_PIXEL_ID,
    GOOGLE_TAG_ID: process.env.GOOGLE_TAG_ID,
    TIKTOK_PIXEL_ID: process.env.TIKTOK_PIXEL_ID,
  };
  return idsPixeis((k) => v[k]);
}

export const temPixeis = (ids: IdsPixeis) => ids.meta !== null || ids.google !== null || ids.tiktok !== null;

/** Nomes dos fornecedores com pixel ativo (para o banner). */
export function fornecedoresAtivos(ids: IdsPixeis): string[] {
  return [ids.meta && "Meta", ids.google && "Google", ids.tiktok && "TikTok"].filter((x): x is string => !!x);
}

/** Origens a juntar à CSP quando há pixels configurados (só nesse caso). */
export function cspPixeis(ids: IdsPixeis): { script: string[]; img: string[]; connect: string[]; frame: string[] } {
  const r = { script: [] as string[], img: [] as string[], connect: [] as string[], frame: [] as string[] };
  if (ids.meta) {
    r.script.push("https://connect.facebook.net");
    r.img.push("https://www.facebook.com");
    r.connect.push("https://www.facebook.com", "https://connect.facebook.net");
  }
  if (ids.google) {
    r.script.push("https://www.googletagmanager.com");
    r.img.push("https://www.googletagmanager.com", "https://*.google-analytics.com", "https://*.g.doubleclick.net", "https://www.google.com");
    r.connect.push("https://*.google-analytics.com", "https://*.analytics.google.com", "https://www.googletagmanager.com", "https://*.g.doubleclick.net", "https://www.google.com");
    r.frame.push("https://www.googletagmanager.com");
  }
  if (ids.tiktok) {
    r.script.push("https://analytics.tiktok.com");
    r.img.push("https://analytics.tiktok.com");
    r.connect.push("https://analytics.tiktok.com", "https://analytics-ipv6.tiktok.com");
  }
  return r;
}

/** Cookies que os pixels deixam no nosso domínio: apagam-se quando o visitante recusa. */
export function cookiesDosPixeis(nomes: string[]): string[] {
  return nomes.filter((n) => n === "_fbp" || n === "_fbc" || n === "_ga" || n.startsWith("_ga_") || n.startsWith("_gcl_")
    || n === "_gid" || n.startsWith("_gat") || n.startsWith("_gac_")
    || n === "_ttp" || n === "_tt_enable_cookie" || n.startsWith("ttcsid"));
}

/** Para onde voltar depois de escolher: só caminhos do próprio site, na língua certa. */
export function caminhoSeguro(lang: string, p: unknown): string {
  const base = `/${lang}`;
  if (typeof p !== "string" || p.length > 300) return base;
  if (p !== base && !p.startsWith(`${base}/`)) return base;
  return /^[A-Za-z0-9/_.-]+$/.test(p) && !p.includes("//") && !p.includes("..") ? p : base;
}

/** Páginas onde os pixels podem contar visitas: só as públicas de apresentação (página inicial,
 *  registo sem convite e textos legais). Nunca a conta, o Super Admin, convites, pilotos ou
 *  qualquer endereço com dados de alguém. */
export function paginaComPixeis(lang: string, caminho: string): boolean {
  const resto = caminho === `/${lang}` ? "" : caminho.startsWith(`/${lang}/`) ? caminho.slice(lang.length + 1) : null;
  return resto !== null && ["", "/registo", "/termos", "/privacidade", "/cookies"].includes(resto);
}
