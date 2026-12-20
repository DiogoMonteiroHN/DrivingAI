// Relatórios de erro da app (passo 13; PLANO §4.30): recebe o relatório que a app guardou
// (drivingai_diag::Report) e grava-o em crash_reports, que só o servidor e o Super Admin
// leem.
//
// - Anónimo por defeito: o PC tem um id aleatório; o user_id só se junta quando é o piloto
//   a usar "Reportar problema" com sessão iniciada.
// - Tudo validado e cortado: tamanhos, tipos, níveis, número de linhas do registo.
// - Volta a apagar dados pessoais no servidor (a app já o faz; aqui é a segunda
//   barreira): e-mails, nomes de utilizador nos caminhos, nomes de PC em caminhos de rede.
// - Limite por PC por dia (um PC em ciclo de erros não enche a base de dados).

export interface Deps {
  /** Quantos relatórios este PC já mandou nas últimas 24 h. */
  enviadosHoje(deviceId: string): Promise<number>;
  guardar(r: Guardar): Promise<void>;
}

export interface Guardar {
  device_id: string;
  user_id: string | null;
  versao: string;
  relatorio: Relatorio;
}

export interface Linha {
  at_ms: number;
  level: "Debug" | "Info" | "Warn" | "Error";
  area: string;
  text: string;
}

export interface Relatorio {
  os: string;
  kind: string;
  area: string;
  message: string;
  description?: string;
  log: Linha[];
}

export const MAX_POR_DIA = 10;
const MAX_LINHAS = 3000;
const KINDS = ["erro", "encravou", "fechou sozinha", "reportado pelo piloto"];
const NIVEIS = ["Debug", "Info", "Warn", "Error"];

/** Segunda barreira contra dados pessoais (a primeira é drivingai_diag::redact na app). */
export function limpar(t: string): string {
  return t
    // E-mails.
    .replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "…@…")
    // Pastas de utilizador (Windows, Linux, macOS).
    .replace(/([A-Za-z]:[\\/]+(?:Users|Documents and Settings)[\\/]+)[^\\/\s"']+/gi, "$1…")
    .replace(/(\/(?:home|Users)\/)[^/\s"']+/g, "$1…")
    // Nomes de PC em caminhos de rede (\\PC\partilha), mas não \\?\ nem \\.\
    .replace(/(^|[\s"'(])(\\\\)(?![?.]\\)[^\\\s"']+/g, "$1$2…");
}

function texto(v: unknown, max: number): string | null {
  if (typeof v !== "string") return null;
  // Sem caracteres de controlo (exceto mudança de linha e tabulação).
  return limpar(v.replace(/[\u0000-\u0008\u000b-\u001f\u007f]/g, "")).slice(0, max);
}

export interface Resposta {
  status: number;
  body: { ok: boolean; erro?: string };
}
const erro = (status: number, e: string): Resposta => ({ status, body: { ok: false, erro: e } });

export async function handle(body: unknown, userId: string | null, deps: Deps): Promise<Resposta> {
  if (!body || typeof body !== "object" || Array.isArray(body)) return erro(400, "relatório inválido");
  const b = body as Record<string, unknown>;
  const device = typeof b.pc_id === "string" && /^[0-9a-f]{32}$/.test(b.pc_id) ? b.pc_id : null;
  if (!device) return erro(400, "id do PC inválido");
  const versao = typeof b.app_version === "string" && /^[0-9A-Za-z.+-]{1,40}$/.test(b.app_version)
    ? b.app_version
    : null;
  if (!versao) return erro(400, "versão inválida");
  const kind = typeof b.kind === "string" && KINDS.includes(b.kind) ? b.kind : null;
  if (!kind) return erro(400, "tipo de relatório inválido");
  const os = texto(b.os, 80), area = texto(b.area, 80), message = texto(b.message, 1000);
  if (os === null || area === null || message === null) return erro(400, "campos em falta");
  const description = b.description === undefined || b.description === null
    ? undefined
    : texto(b.description, 4000) ?? undefined;
  if (!Array.isArray(b.log)) return erro(400, "registo inválido");
  const log: Linha[] = [];
  for (const e of b.log.slice(-MAX_LINHAS)) {
    if (!e || typeof e !== "object") continue;
    const o = e as Record<string, unknown>;
    const t = texto(o.text, 1000), a = texto(o.area, 40);
    if (t === null || a === null || !NIVEIS.includes(o.level as string)) continue;
    const at = typeof o.at_ms === "number" && Number.isFinite(o.at_ms) && o.at_ms >= 0 ? Math.floor(o.at_ms) : 0;
    log.push({ at_ms: at, level: o.level as Linha["level"], area: a, text: t });
  }

  if ((await deps.enviadosHoje(device)) >= MAX_POR_DIA) {
    return erro(429, "demasiados relatórios deste PC hoje");
  }
  await deps.guardar({
    device_id: device,
    // Só "Reportar problema" com sessão liga o relatório à conta.
    user_id: kind === "reportado pelo piloto" ? userId : null,
    versao,
    relatorio: { os, kind, area, message, ...(description ? { description } : {}), log },
  });
  return { status: 201, body: { ok: true } };
}
