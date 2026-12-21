// Registo do piloto (PLANO §4.21): perfil + morada obrigatória, validada sem custos.
//
// Lógica pura, com as dependências injetadas (base de dados, rede, limite de pedidos),
// para se testar sem Supabase. `index.ts` liga-a ao Deno e ao supabase-js.
//
// Ordem:
// 1. limite de pedidos por piloto (registos em série esgotariam os serviços públicos);
// 2. validação de tipos e tamanhos (o corpo é JSON de fora);
// 3. morada: formato e país aberto; ViaCEP/Photon (serviço em baixo → "por confirmar");
// 4. `registar` com a sessão DO PILOTO (RLS e colunas permitidas aplicam-se);
// 5. só se o serviço confirmou: `validada_em`/`fonte` escritos com o papel do servidor.
// ⚠️ Idade mínima por decidir (RGPD art. 8.º): quando decidida, verificar aqui.

import { checkAddress, type Fetcher } from "../_shared/morada.ts";

export interface Deps {
  fetcher: Fetcher;
  /** true se o piloto ainda pode tentar (ex.: 5 tentativas por hora). */
  allow(userId: string): Promise<boolean>;
  /** Chama public.registar com o JWT do piloto. Erro → mensagem curta. */
  registar(perfil: Perfil, morada: Morada): Promise<{ ok: true } | { ok: false; erro: string; status?: number }>;
  /** Marca como validada (papel do servidor) SÓ se a morada guardada ainda for esta
   *  (public.marcar_morada_validada). `false` se mudou entretanto. */
  marcarValidada(userId: string, fonte: "photon" | "viacep", morada: Morada): Promise<boolean>;
  /** A língua está no registo (`public.linguas`) em beta ou ativa? */
  linguaDisponivel(codigo: string): Promise<boolean>;
  /** A língua por defeito do país (`public.countries.lingua`), se estiver disponível; senão
   *  null. */
  linguaDoPais(pais: string): Promise<string | null>;
}

export interface Perfil {
  nome: string;
  apelido: string;
  data_nascimento: string;
  nome_publico: string;
  lingua?: string;
}

export interface Morada {
  rua: string;
  /** Opcional: moradas rurais sem número de porta. */
  numero?: string;
  complemento?: string;
  codigo_postal: string;
  localidade: string;
  /** Opcional: países sem região na morada (ex.: Luxemburgo, Malta). */
  regiao?: string;
  pais: string;
}

export interface Resposta {
  status: number;
  body: { ok: boolean; erro?: string; morada_validada?: boolean };
}

const MAX = { nome: 80, apelido: 80, rua: 160, numero: 20, complemento: 80, localidade: 80, regiao: 80 } as const;

function text(v: unknown, max: number, opcional = false): string | undefined | null {
  if (v === undefined || v === null || v === "") return opcional ? undefined : null;
  if (typeof v !== "string") return null;
  const t = v.replace(/[\u0000-\u001f\u007f]/g, "").trim();
  if (!t) return opcional ? undefined : null;
  return t.length <= max ? t : null;
}

const erro = (status: number, e: string): Resposta => ({ status, body: { ok: false, erro: e } });

/** Código de língua com país (pt-PT). Quais existem e estão abertas diz a base de dados
 *  (`public.linguas`, passo 6.7), que volta a confirmar ao gravar. */
const CODIGO_LINGUA = /^[a-z]{2}-[A-Z]{2}$/;
/** Sem língua no pedido e sem língua disponível para o país: inglês (como antes do 6.7). */
const LINGUA_RESERVA = "en-GB";

/** Idade mínima para criar conta: 16 anos, o máximo da idade do consentimento digital na UE
 *  (RGPD art. 8.º; os países vão de 13 a 16), por isso serve em todos sem pedir a
 *  autorização dos pais. Baixar por país só depois de confirmado (PLANO §4, Menores). */
export const IDADE_MINIMA = 16;

/** A pessoa nascida em `nascimento` (AAAA-MM-DD) já fez `anos` em `hoje` (AAAA-MM-DD)? */
export function temIdade(nascimento: string, hoje: string, anos = IDADE_MINIMA): boolean {
  const limite = `${String(Number(hoje.slice(0, 4)) - anos).padStart(4, "0")}${hoje.slice(4)}`;
  return nascimento <= limite;
}

/** AAAA-MM-DD que existe no calendário, depois de 1900 e antes de hoje. */
function dataValida(v: unknown): string | null {
  if (typeof v !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(v)) return null;
  const d = new Date(`${v}T00:00:00Z`);
  if (Number.isNaN(d.getTime()) || d.toISOString().slice(0, 10) !== v) return null;
  const hoje = new Date().toISOString().slice(0, 10);
  return v > "1900-01-01" && v < hoje ? v : null;
}

export async function handle(userId: string | null, body: unknown, deps: Deps): Promise<Resposta> {
  if (!userId) return erro(401, "sessão em falta");
  if (!body || typeof body !== "object") return erro(400, "pedido inválido");
  const b = body as Record<string, unknown>;
  const p = (b.perfil ?? {}) as Record<string, unknown>;
  const m = (b.morada ?? {}) as Record<string, unknown>;
  if (typeof p !== "object" || typeof m !== "object") return erro(400, "pedido inválido");

  const perfil = {
    nome: text(p.nome, MAX.nome),
    apelido: text(p.apelido, MAX.apelido),
    data_nascimento: dataValida(p.data_nascimento),
    nome_publico: typeof p.nome_publico === "string" && /^[A-Za-z0-9_.-]{3,24}$/.test(p.nome_publico)
      ? p.nome_publico
      : null,
    // Sem língua no pedido: a do país, escolhida depois de a morada ser confirmada.
    lingua: p.lingua === undefined
      ? undefined
      : typeof p.lingua === "string" && CODIGO_LINGUA.test(p.lingua)
      ? p.lingua
      : null,
  };
  for (const [k, v] of Object.entries(perfil)) {
    if (v === null) return erro(400, `campo inválido: ${k}`);
  }
  if (!temIdade(perfil.data_nascimento as string, new Date().toISOString().slice(0, 10))) {
    return erro(400, "idade mínima");
  }
  // Uma língua em preparação (ou que não existe) não se escolhe.
  if (typeof perfil.lingua === "string") {
    const disponivel = await deps.linguaDisponivel(perfil.lingua).catch(() => null);
    if (disponivel === null) return erro(503, "não foi possível registar; tenta outra vez");
    if (!disponivel) return erro(400, "campo inválido: lingua");
  }
  const morada = {
    rua: text(m.rua, MAX.rua),
    numero: text(m.numero, MAX.numero, true),
    complemento: text(m.complemento, MAX.complemento, true),
    localidade: text(m.localidade, MAX.localidade),
    regiao: text(m.regiao, MAX.regiao, true),
  };
  for (const [k, v] of Object.entries(morada)) {
    if (v === null) return erro(400, `campo inválido: ${k}`);
  }
  // No Brasil o estado (UF) confere-se com o CEP: aí continua obrigatório.
  if (String(m.pais ?? "").toUpperCase() === "BR" && !morada.regiao) return erro(400, "campo inválido: regiao");

  // Só conta para o limite quem chega a consultar os serviços (erros de escrita não).
  if (!(await deps.allow(userId))) return erro(429, "demasiadas tentativas; tenta daqui a pouco");
  const check = await checkAddress(deps.fetcher, {
    pais: m.pais,
    codigo_postal: m.codigo_postal,
    localidade: morada.localidade,
    regiao: morada.regiao,
  });
  if (!check.ok || !check.codigo_postal) return erro(400, check.motivo ?? "morada inválida");

  if (perfil.lingua === undefined) {
    const doPais = await deps.linguaDoPais(String(m.pais).toUpperCase()).catch(() => undefined);
    if (doPais === undefined) return erro(503, "não foi possível registar; tenta outra vez");
    perfil.lingua = doPais ?? LINGUA_RESERVA;
  }

  const final: Morada = {
    ...(morada as Omit<Morada, "codigo_postal" | "pais">),
    codigo_postal: check.codigo_postal,
    pais: String(m.pais).toUpperCase(),
  };
  const r = await deps.registar(perfil as Perfil, final);
  if (!r.ok) return erro(r.status ?? 409, r.erro);

  const validada = check.fonte === "photon" || check.fonte === "viacep";
  if (validada) {
    // Se falhar, a conta fica criada com a morada por confirmar (nunca se desfaz o registo).
    try {
      const marcada = await deps.marcarValidada(userId, check.fonte as "photon" | "viacep", final);
      return { status: 201, body: { ok: true, morada_validada: marcada } };
    } catch {
      return { status: 201, body: { ok: true, morada_validada: false } };
    }
  }
  return { status: 201, body: { ok: true, morada_validada: false } };
}
