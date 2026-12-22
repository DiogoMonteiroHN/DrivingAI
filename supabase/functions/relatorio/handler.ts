// Relatórios de erro da app (passo 13; PLANO §4.30): recebe o relatório que a app guardou
// (drivingai_diag::Report) e grava-o em crash_reports, que só o servidor e o Super Admin
// leem.
//
// - Anónimo por defeito: o PC tem um id aleatório; o user_id só se junta quando é o piloto
//   a usar "Reportar problema" com sessão iniciada. Nesse caso o id do PC NÃO se guarda
//   (fica um id aleatório só daquele relatório), para não ligar os relatórios anónimos
//   desse PC à conta.
// - Tudo validado e cortado: tamanhos, tipos, níveis, número de linhas do registo. Corta
//   ANTES de limpar (a limpeza nunca corre sobre texto enorme) e tira surrogates soltos
//   (o jsonb do Postgres recusa-os).
// - Volta a apagar dados pessoais no servidor (a app já o faz; aqui é a segunda
//   barreira): e-mails, nomes de utilizador nos caminhos, nomes de PC em caminhos de rede,
//   endereços IP públicos.
// - Limites que o cliente não escolhe, contados de forma atómica na base de dados (função
//   guardar_relatorio): por PC por dia, por IP por dia (só um hash do IP, com sal que muda
//   todos os dias) e um teto global por hora.

export interface Deps {
  /** Grava se nenhum limite foi passado; "limite" se algum foi. */
  guardar(r: Guardar): Promise<"ok" | "limite">;
  /** O piloto da sessão (só se pergunta no "Reportar problema"; null sem sessão). */
  piloto(): Promise<string | null>;
  /** Id aleatório (32 hex) para um relatório ligado à conta. */
  idAleatorio(): string;
}

export interface Guardar {
  /** O id que fica no relatório (o do PC, ou aleatório se ligado à conta). */
  device_id: string;
  /** O id real do PC, só para os limites (não se guarda no relatório). */
  limite_pc: string;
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

const MAX_LINHAS = 3000;
const KINDS = ["erro", "encravou", "fechou sozinha", "reportado pelo piloto"];
const NIVEIS = ["Debug", "Info", "Warn", "Error"];
const PILOTO = "reportado pelo piloto";

/** IPv4 privado, local ou reservado (fica: é a rede de casa, ex.: telemetria em 192.168.x). */
function ipv4Privado(p: number[]): boolean {
  const [a, b] = p;
  return a === 10 || a === 127 || a === 0 || a >= 224 ||
    (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) || (a === 169 && b === 254) ||
    (a === 100 && b >= 64 && b <= 127);
}

/** Nome depois de "Users\": até ao separador seguinte; se for frase solta, só a 1.ª palavra
 * (as mesmas regras do drivingai_diag::redact). */
function nome(resto: string): string {
  const palavras = resto.split(/\s+/).length;
  return palavras > 1 ? resto.slice(0, resto.search(/\s/)) : resto;
}

/** Segunda barreira contra dados pessoais (a primeira é drivingai_diag::redact na app). */
export function limpar(t: string): string {
  return t
    // E-mails (quantificadores limitados: nada de tempo quadrático).
    .replace(/[A-Za-z0-9._%+-]{1,64}@[A-Za-z0-9-]{1,63}(?:\.[A-Za-z0-9-]{1,63}){0,8}\.[A-Za-z]{2,24}/g, "…@…")
    // Pastas de utilizador: qualquer separador + users|home|documents and settings +
    // separador, em maiúsculas ou minúsculas (C:\Users, /mnt/c/users, \\SRV\c$\Users, /home).
    .replace(
      /([\\/](?:users|home|documents and settings)[\\/]+)([^\\/"';:,|<>\r\n\t]+)(?=([\\/])?)/gi,
      (_m, pre: string, n: string, sep: string | undefined) => {
        // Com separador a seguir, tudo até ele é o nome da pasta (tenha as palavras que tiver).
        const fica = sep ? "" : n.slice(nome(n).length);
        return `${pre}…${fica}`;
      },
    )
    // \\?\UNC\SERVIDOR\partilha → o servidor sai.
    .replace(/(\\\\[?.]\\UNC\\+)[^\\\s"']+/gi, "$1…")
    // Nomes de PC em caminhos de rede (\\PC\partilha, path=\\PC), mas não \\?\ nem \\.\
    // Só no início de uma palavra: em "C:\\Users" (barras duplicadas) não há PC nenhum.
    .replace(/(^|[\s"'(=[<])(\\\\)(?![?.]\\)[^\\\s"']+/g, "$1$2…")
    // Endereços IP públicos (os privados ficam).
    .replace(/\b(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})\b/g, (m, ...g: string[]) => {
      const p = g.slice(0, 4).map(Number);
      if (p.some((x) => x > 255)) return m;
      return ipv4Privado(p) ? m : "…ip…";
    })
    .replace(
      /(?<![0-9A-Za-z:])(?:[0-9A-Fa-f]{1,4}:){7}[0-9A-Fa-f]{1,4}(?![0-9A-Za-z:])|(?<![0-9A-Za-z:])(?:[0-9A-Fa-f]{1,4}:){1,6}:(?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4}){0,5})?(?![0-9A-Za-z:])/g,
      (m) => /^(fe[89ab]|f[cd])/i.test(m) ? m : "…ip…",
    );
}

/** Tira metades de pares UTF-16 soltas (o jsonb recusa-as). */
function semSurrogatesSoltos(t: string): string {
  return t.replace(/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g, "");
}

function texto(v: unknown, max: number): string | null {
  if (typeof v !== "string") return null;
  // Corta antes de limpar (com folga para o que a limpeza encurta), limpa e volta a cortar.
  const curto = v.slice(0, max * 2)
    // Sem caracteres de controlo (exceto mudança de linha e tabulação).
    .replace(/[\u0000-\u0008\u000b-\u001f\u007f]/g, "");
  return semSurrogatesSoltos(limpar(semSurrogatesSoltos(curto)).slice(0, max));
}

export interface Resposta {
  status: number;
  body: { ok: boolean; erro?: string };
}
const erro = (status: number, e: string): Resposta => ({ status, body: { ok: false, erro: e } });

export async function handle(body: unknown, deps: Deps): Promise<Resposta> {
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
    const at = typeof o.at_ms === "number" && Number.isFinite(o.at_ms) && o.at_ms >= 0
      ? Math.min(Math.floor(o.at_ms), Number.MAX_SAFE_INTEGER)
      : 0;
    log.push({ at_ms: at, level: o.level as Linha["level"], area: a, text: t });
  }

  // Só "Reportar problema" com sessão liga o relatório à conta (e só aí se pergunta quem é).
  const userId = kind === PILOTO ? await deps.piloto() : null;
  const r = await deps.guardar({
    device_id: userId ? deps.idAleatorio() : device,
    limite_pc: device,
    user_id: userId,
    versao,
    relatorio: { os, kind, area, message, ...(description ? { description } : {}), log },
  });
  if (r === "limite") return erro(429, "demasiados relatórios; tenta amanhã");
  return { status: 201, body: { ok: true } };
}
