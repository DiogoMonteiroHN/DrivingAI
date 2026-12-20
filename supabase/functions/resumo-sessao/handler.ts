// Resumo de cada sessão para a licença (passo 2.4). A app manda, com o JWT do piloto:
//   {"session_id": "<uuid>", "resumo": {km, incidentes, contactos, saidas_pista,
//    acidentes_causados, penalizacoes, voltas_apagadas, adversarios, terminou}}
// O servidor valida, tira o tipo e as voltas válidas da base de dados (não da app), guarda
// uma vez por sessão e recalcula a licença com o motor de _shared/licenca.ts.

import { eventosDoResumo, type Guardado, licencaDe, type Sessao, validarResumo } from "../_shared/resumo.ts";

export interface Deps {
  piloto(): Promise<string | null>;
  sessao(user: string, session: string): Promise<(Sessao & { estado: string }) | null>;
  guardar(user: string, session: string, resumo: unknown, eventos: string[]): Promise<string>;
  resumos(user: string): Promise<Guardado[]>;
  gravarLicenca(user: string, l: { nivel: string; pontos: number; seguranca: number | null; corridas_limpas: number }): Promise<void>;
}

export interface Resposta {
  status: number;
  body: { ok: boolean; erro?: string; nivel?: string; pontos?: number };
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
  if (s.estado === "repetido") return erro(409, "resumo já enviado");
  const eventos = eventosDoResumo(resumo, s);
  const r = await deps.guardar(user, b.session_id, resumo, eventos);
  if (r === "limite") return erro(429, "resumos a mais hoje");
  if (r === "repetido") return erro(409, "resumo já enviado");
  if (r !== "ok") return erro(404, "sessão desconhecida");
  const l = licencaDe(await deps.resumos(user));
  await deps.gravarLicenca(user, l);
  return { status: 201, body: { ok: true, nivel: l.nivel, pontos: l.pontos } };
}
