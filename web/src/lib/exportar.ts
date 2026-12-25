// Exportar os meus dados (RGPD art. 15/20): a função `exportar_meus_dados` (base de dados)
// junta tudo o que é do piloto; aqui só se transforma para descarregar (JSON, CSV das voltas
// e links curtos para os ficheiros), sem rede (testado em Node).
import { nomeCarroCerto } from "./carros.ts";

/** Validade dos links dos ficheiros (telemetria e clips), em segundos. */
export const VALIDADE_LINKS_S = 15 * 60;

/** Os buckets com ficheiros do piloto: as voltas, a telemetria completa delas e os clips. */
export const BUCKETS = ["laps", "telemetria", "clips"] as const;
export type FicheiroDoPiloto = { bucket: (typeof BUCKETS)[number]; caminho: string };

export const FORMATOS = ["json", "csv", "links"] as const;
export type Formato = (typeof FORMATOS)[number];

export const ERROS_EXPORTAR = ["reentrar", "dois_passos", "muitas", "perfil", "falhou"] as const;
export type ErroExportar = (typeof ERROS_EXPORTAR)[number];

/** Mensagem de erro da base de dados → chave da página. */
export function erroExportar(mensagem: string | null | undefined): ErroExportar {
  const m = (mensagem ?? "").trim();
  return (ERROS_EXPORTAR as readonly string[]).includes(m) ? m as ErroExportar : "falhou";
}

type Linha = Record<string, unknown>;
const lista = (v: unknown): Linha[] => (Array.isArray(v) ? v.filter((x) => x && typeof x === "object") as Linha[] : []);

/** Uma célula de CSV: entre aspas se precisar; nunca começa por = + - @ (fórmulas no Excel). */
export function celula(v: unknown): string {
  if (v === null || v === undefined) return "";
  let s = typeof v === "object" ? JSON.stringify(v) : String(v);
  if (/^[=+\-@\t\r]/.test(s) && !/^-?\d+(\.\d+)?$/.test(s)) s = `'${s}`;
  return /[",\r\n;]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
}

/** Tempo em ms → m:ss.mmm (sem língua: é um ficheiro de dados). */
export function tempo(ms: unknown): string {
  if (typeof ms !== "number" || !Number.isFinite(ms) || ms < 0) return "";
  const m = Math.floor(ms / 60000);
  const s = Math.floor((ms % 60000) / 1000);
  return `${m}:${String(s).padStart(2, "0")}.${String(Math.round(ms % 1000)).padStart(3, "0")}`;
}

const COLUNAS = ["sessao", "data", "jogo", "pista", "carro", "tipo_sessao", "volta", "tempo", "tempo_ms", "s1_ms", "s2_ms", "s3_ms", "valida", "combustivel_kg", "desgaste_pct", "ficheiro", "carro_nome"];

/** CSV das voltas (uma por linha), com os dados da sessão; `carro_nome` (F1 2026, F2…) no fim,
 *  para as colunas de antes não mudarem de sítio. `certas`: os ids das voltas em que se
 *  sabe a categoria (sem isso, uma de F1 fica por confirmar). Separador vírgula, UTF-8 com BOM. */
export function voltasCsv(dados: Linha, certas: ReadonlySet<string> = new Set()): string {
  const sessoes = new Map(lista(dados.sessions).map((s) => [String(s.id), s]));
  const linhas = lista(dados.laps).map((l) => {
    const s = sessoes.get(String(l.session_id)) ?? {};
    return [l.session_id, s.created_at, s.jogo, s.pista, s.carro, s.tipo_sessao, l.numero, tempo(l.tempo_ms), l.tempo_ms,
      l.s1_ms, l.s2_ms, l.s3_ms, l.valida, l.combustivel_kg, l.desgaste_pct, l.ficheiro_storage,
      typeof s.carro === "string" ? nomeCarroCerto(s.carro, certas.has(String(l.id)), "pt", String(s.jogo)) ?? s.carro : null].map(celula).join(",");
  });
  return "\uFEFF" + [COLUNAS.join(","), ...linhas].join("\r\n") + "\r\n";
}

/** Uma resposta da Vercel tem no máximo 4,5 MB: acima de 4 MB o JSON vai sem espaços. */
export const MAX_LEGIVEL = 4_000_000;

/** O JSON a descarregar: legível (uma linha por valor) enquanto couber. O quadro dos concorrentes
 *  tem perto de 20 000 números por corrida comprida, e com um por linha 20 delas não cabiam. */
export function corpoJson(dados: unknown, max = MAX_LEGIVEL): string {
  const legivel = JSON.stringify(dados, null, 1);
  return Buffer.byteLength(legivel) <= max ? legivel : JSON.stringify(dados);
}

/** Ficheiros do próprio no Storage (parte 'ficheiros': caminhos das voltas e da telemetria
 *  completa, com o bucket à frente, e ids dos clips enviados). Só os da pasta dele. */
export function ficheirosDoPiloto(dados: Linha, uid: string): FicheiroDoPiloto[] {
  const pasta = `${uid}/`;
  const ok = (c: string) => c.startsWith(pasta) && !c.includes("..") && c.length <= 300;
  const textos = (v: unknown) => (Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []);
  // Uma base de dados sem a telemetria completa não manda a lista `telemetria`.
  const voltas = (["laps", "telemetria"] as const).flatMap((bucket) => textos(dados[bucket])
    .map((c) => (c.startsWith(`${bucket}/`) ? c.slice(bucket.length + 1) : ""))
    .filter(ok).map((caminho) => ({ bucket, caminho })));
  const clips = textos(dados.clips)
    .map((id) => (/^[0-9a-f-]{36}$/.test(id) ? `${uid}/${id}.mp4` : ""))
    .filter(ok).map((caminho) => ({ bucket: "clips" as const, caminho }));
  return [...voltas, ...clips];
}

/** Partes da exportação (função `exportar_meus_dados`) e o que cada formato pede. */
export const PARTES = ["conta", "voltas", "conversas", "ficheiros"] as const;
export type Parte = (typeof PARTES)[number];

/** Formato + parte pedidos pelo formulário → pedido válido, ou null. */
export function pedidoExportar(formato: unknown, parte: unknown, pagina: unknown):
  { formato: Formato; parte: Parte; pagina: number } | null {
  const p = typeof pagina === "string" && /^\d{1,6}$/.test(pagina) ? Number(pagina) : 0;
  if (formato === "json" && (parte === "conta" || parte === "voltas" || parte === "conversas")) return { formato, parte, pagina: parte === "conta" ? 0 : p };
  if (formato === "csv" && parte === "voltas") return { formato, parte, pagina: p };
  if (formato === "links" && parte === "ficheiros") return { formato, parte, pagina: p };
  return null;
}

/** Nome do ficheiro descarregado. */
export function nomeFicheiro(formato: Formato, parte: Parte, pagina: number, agora: Date): string {
  const d = agora.toISOString().slice(0, 10);
  const ext = formato === "json" ? "json" : formato === "csv" ? "csv" : "txt";
  return parte === "conta" ? `lapsmate-${d}-conta.${ext}` : `lapsmate-${d}-${parte}-${pagina + 1}.${ext}`;
}

/** O `Origin` de um POST é deste site? Sem `Origin` (browsers antigos) fica o SameSite dos
 *  cookies. Vale a origem do pedido e a origem pública configurada (`SITE_URL`, só do servidor,
 * `https`, ou `http` em localhost): atrás de um proxy fora da Vercel, o `request.url` é a porta interna do
 *  Next e o próprio site seria recusado. Outro site não consegue mandar nenhuma das duas. */
export function origemDoSite(origem: string | null, urlPedido: string, siteUrl: string | undefined): boolean {
  if (origem === null) return true;
  if (origem === new URL(urlPedido).origin) return true;
  try {
    const s = new URL(siteUrl ?? "");
    return (s.protocol === "https:" || (s.protocol === "http:" && s.hostname === "localhost")) && origem === s.origin;
  } catch {
    return false;
  }
}
