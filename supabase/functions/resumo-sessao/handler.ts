// Resumo de cada sessão para a licença (passo 2.4). A app manda, com o JWT do piloto:
//   {"session_id": "<uuid>", "resumo": {km, incidentes, contactos, saidas_pista,
//    acidentes_causados, penalizacoes, voltas_apagadas, adversarios, terminou}}
// O servidor valida, tira o tipo e as voltas válidas da base de dados (não da app), guarda
// uma vez por sessão e recalcula a licença com o motor de _shared/licenca.ts.

import {
  coerente,
  eventosDoResumo,
  type Guardado,
  licencaDe,
  pontosQueContam,
  positivosDoDia,
  type Sessao,
  validarResumo,
} from "../_shared/resumo.ts";

export interface Deps {
  piloto(): Promise<string | null>;
  sessao(user: string, session: string): Promise<(Sessao & { estado: string }) | null>;
  /** Guarda (só se o tipo ainda for `tipo`); pontos = os de cada evento depois do limite. */
  guardar(user: string, session: string, tipo: string, resumo: unknown, eventos: string[], pontos: number[]): Promise<string>;
  /** Todos os resumos (por ordem) e o id do último (para não gravar uma licença velha). */
  resumos(user: string): Promise<{ lista: Guardado[]; ate: number }>;
  gravarLicenca(
    user: string,
    ate: number,
    l: { nivel: string; pontos: number; seguranca: number | null; corridas_limpas: number },
  ): Promise<void>;
  /** Dia de hoje (UTC, AAAA-MM-DD). */
  hoje(): string;
}

export interface Resposta {
  status: number;
  body: { ok: boolean; erro?: string; nivel?: string; pontos?: number; repetido?: boolean };
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const erro = (status: number, e: string): Resposta => ({ status, body: { ok: false, erro: e } });

export async function handle(body: unknown, deps: Deps): Promise<Resposta> {
  const user = await deps.piloto();
  if (!user) return erro(401, "sem sessão");
  if (!body || typeof body !== "object" || Array.isArray(body)) return erro(400, "pedido inválido");
  const b = body as Record<string, unknown>;
  if (typeof b.session_id !== "string" || !UUID.test(b.session_id)) return erro(400, "sessão inválida");
  const resumo = validarResumo(b.resumo);
  if (!resumo) return erro(400, "resumo inválido");
  const s = await deps.sessao(user, b.session_id);
  if (!s || s.estado === "sessao") return erro(404, "sessão desconhecida");
  if (s.estado === "antiga") return erro(410, "sessão antiga demais");
  // Já enviado (ex.: a resposta perdeu-se): não grava outra vez, mas recalcula a licença.
  if (s.estado === "repetido") return repetido(await recalcular(user, deps));
  if (!coerente(resumo, s)) return erro(422, "o resumo não bate com as voltas gravadas");
  const eventos = eventosDoResumo(resumo, s);
  const antes = await deps.resumos(user);
  const pontos = pontosQueContam(eventos, positivosDoDia(antes.lista, deps.hoje()));
  const r = await deps.guardar(user, b.session_id, s.tipo, resumo, eventos, pontos);
  if (r === "limite") return erro(429, "resumos a mais hoje");
  if (r === "antiga") return erro(410, "sessão antiga demais");
  if (r === "repetido") return repetido(await recalcular(user, deps));
  if (r !== "ok") return erro(404, "sessão desconhecida");
  return recalcular(user, deps);
}

const repetido = (r: Resposta): Resposta => ({ status: 200, body: { ...r.body, repetido: true } });

async function recalcular(user: string, deps: Deps): Promise<Resposta> {
  const { lista, ate } = await deps.resumos(user);
  const l = licencaDe(lista);
  await deps.gravarLicenca(user, ate, l);
  return { status: 201, body: { ok: true, nivel: l.nivel, pontos: l.pontos } };
}
