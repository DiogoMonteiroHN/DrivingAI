// Corrigir a morada (RGPD art. 16), pedido do Diogo a 21/12. As mesmas validações do registo
// (registo/handler.ts): tamanhos, código postal e localidade conferidos no ViaCEP (Brasil) ou
// no Photon (UE); serviço em baixo → fica "por confirmar", como no registo.
// O PAÍS NÃO MUDA aqui: é o da morada guardada (mudar de país mexe em onde se vende e no IVA;
// faz-se por e-mail). A morada de faturação (billing_details, Stripe) não se toca.
// Grava com a sessão do piloto (RLS e colunas permitidas; o trigger da base de dados põe a
// morada como não validada) e só depois, se o serviço confirmou, marca-a validada com o papel
// do servidor (marcar_morada_validada, que só marca se a morada guardada ainda for esta).

import { checkAddress, type Fetcher } from "../_shared/morada.ts";

export interface Morada {
  rua: string;
  numero?: string;
  complemento?: string;
  codigo_postal: string;
  localidade: string;
  regiao?: string;
  pais: string;
}

export interface Deps {
  fetcher: Fetcher;
  allow(userId: string): Promise<boolean>;
  /** O país da morada guardada (sessão do piloto); null se não tem morada. */
  paisAtual(): Promise<string | null>;
  /** Grava com a sessão do piloto. `validada`: continua confirmada depois de gravar (a base
   *  de dados só tira a confirmação quando a morada muda). Erro → chave curta. */
  guardar(morada: Morada): Promise<{ ok: true; validada: boolean } | { ok: false; erro: string; status: number }>;
  marcarValidada(userId: string, fonte: "photon" | "viacep", morada: Morada): Promise<boolean>;
}

export interface Resposta {
  status: number;
  body: { ok: boolean; erro?: string; morada_validada?: boolean };
}

// Iguais aos do registo (registo/handler.ts).
const MAX = { rua: 160, numero: 20, complemento: 80, localidade: 80, regiao: 80 } as const;
function text(v: unknown, max: number, opcional = false): string | undefined | null {
  if (v === undefined || v === null || v === "") return opcional ? undefined : null;
  if (typeof v !== "string") return null;
  const t = v.replace(/[\u0000-\u001f\u007f]/g, "").trim();
  if (!t) return opcional ? undefined : null;
  return t.length <= max ? t : null;
}

const erro = (status: number, e: string): Resposta => ({ status, body: { ok: false, erro: e } });

/** Erro da base de dados ao gravar → chave curta e estado HTTP. A região (código da lista
 *  oficial) só muda uma vez a cada 30 dias com a sessão do piloto (migração
 *  20261220046000: o trigger recusa com "regiao_recente"). */
export function erroGuardar(e: { code?: string; message?: string }): { erro: string; status: number } {
  if (typeof e.message === "string" && e.message.startsWith("regiao_recente")) return { erro: "regiao_recente", status: 409 };
  if (e.code?.startsWith("22") || e.code === "23514") return { erro: "campo", status: 400 };
  return { erro: "falhou", status: 500 };
}

export async function handle(userId: string | null, body: unknown, deps: Deps): Promise<Resposta> {
  if (!userId) return erro(401, "sessao");
  if (!body || typeof body !== "object") return erro(400, "pedido");
  const m = ((body as Record<string, unknown>).morada ?? null) as Record<string, unknown> | null;
  if (!m || typeof m !== "object") return erro(400, "pedido");
  const campos = {
    rua: text(m.rua, MAX.rua),
    numero: text(m.numero, MAX.numero, true),
    complemento: text(m.complemento, MAX.complemento, true),
    localidade: text(m.localidade, MAX.localidade),
    regiao: text(m.regiao, MAX.regiao, true),
  };
  for (const [k, v] of Object.entries(campos)) {
    if (v === null) return erro(400, `campo:${k}`);
  }
  const pais = await deps.paisAtual();
  if (!pais) return erro(409, "sem_morada");
  // Um país no pedido diferente do guardado: não se muda aqui.
  if (m.pais !== undefined && String(m.pais).toUpperCase() !== pais) return erro(400, "pais");
  if (pais === "BR" && !campos.regiao) return erro(400, "campo:regiao");

  if (!(await deps.allow(userId))) return erro(429, "muitas");
  const check = await checkAddress(deps.fetcher, { pais, codigo_postal: m.codigo_postal, localidade: campos.localidade, regiao: campos.regiao });
  if (!check.ok || !check.codigo_postal) return { status: 400, body: { ok: false, erro: `morada:${check.motivo ?? "invalida"}` } };

  const final: Morada = { ...(campos as Omit<Morada, "codigo_postal" | "pais">), codigo_postal: check.codigo_postal, pais };
  const g = await deps.guardar(final);
  if (!g.ok) return erro(g.status, g.erro);
  // Sem mudanças numa morada já confirmada: continua confirmada.
  if (g.validada) return { status: 200, body: { ok: true, morada_validada: true } };
  if (check.fonte === "photon" || check.fonte === "viacep") {
    try {
      return { status: 200, body: { ok: true, morada_validada: await deps.marcarValidada(userId, check.fonte, final) } };
    } catch {
      return { status: 200, body: { ok: true, morada_validada: false } };
    }
  }
  return { status: 200, body: { ok: true, morada_validada: false } };
}
