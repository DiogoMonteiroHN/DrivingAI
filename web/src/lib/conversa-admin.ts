// Super Admin → Conversa por voz (docs/CHAMADA.md, 1.2 e 2.1; no servidor chama-se "chamada"):
// ler o estado que a base de dados devolve, validar o que o formulário manda e dizer o que falta.
// A base de dados volta a verificar tudo. Sem rede nem segredos: testado em conversa-admin.test.ts.

export const LINGUAS_CONVERSA = ["pt-PT", "pt-BR", "es-ES", "en-GB"] as const;
export type LinguaConversa = (typeof LINGUAS_CONVERSA)[number];
/** As que o servidor já sabe preparar na ElevenLabs (POR_LINGUA em _shared/chamada-agente.ts). */
export const LINGUAS_PRONTAS: readonly LinguaConversa[] = ["pt-PT"];
export const linguaConversa = (v: unknown): v is LinguaConversa => (LINGUAS_CONVERSA as readonly unknown[]).includes(v);

/** O engenheiro e as três vozes dos especialistas (GRUPO_VOZ no servidor). */
export const PAPEIS = ["engenheiro", "voz1", "voz2", "voz3"] as const;
export type Papel = (typeof PAPEIS)[number];
export type Vozes = Record<Papel, string>;
const VOZ = /^[A-Za-z0-9]{8,64}$/;

export const NOMES_SEGREDO = ["elevenlabs", "modelo", "webhook"] as const;
export type NomeSegredo = (typeof NOMES_SEGREDO)[number];
/** Os formatos que a base de dados aceita. */
const SEGREDO: Record<NomeSegredo, RegExp> = {
  elevenlabs: /^[A-Za-z0-9_-]{20,200}$/, modelo: /^[A-Za-z0-9_-]{43,128}$/, webhook: /^[A-Za-z0-9_-]{16,200}$/,
};

// ---- Limites ---------------------------------------------------------------------------

/** Os limites da base de dados. `casas` = casas decimais; `fator` = o que se escreve vezes isto é o
 *  que se guarda (a duração escreve-se em minutos e guarda-se em segundos). */
export const LIMITES = {
  max_segundos: { min: 1, max: 10, casas: 2, fator: 60 },
  max_respostas: { min: 1, max: 60, casas: 0, fator: 1 },
  minutos_piloto_mes: { min: 0, max: 600, casas: 0, fator: 1 },
  minutos_beta_mes: { min: 0, max: 600, casas: 0, fator: 1 },
  teto_eur_piloto: { min: 0, max: 10_000, casas: 2, fator: 1 },
  teto_minutos_mes: { min: 0, max: 100_000, casas: 0, fator: 1 },
  teto_eur_mes: { min: 0, max: 10_000, casas: 2, fator: 1 },
  creditos_reserva: { min: 0, max: 10_000_000, casas: 0, fator: 1 },
} as const;
export type Limite = keyof typeof LIMITES;
export const NOMES_LIMITE = Object.keys(LIMITES) as Limite[];

/** Um campo do formulário ("25,50" ou "25.50") → o valor a guardar; null se não serve. */
export function lerLimite(nome: Limite, v: unknown): number | null {
  const l = LIMITES[nome];
  const t = typeof v === "string" ? v.trim().replace(",", ".") : "";
  if (!/^\d{1,8}(\.\d{1,2})?$/.test(t) || (l.casas === 0 && t.includes("."))) return null;
  const n = Number(t);
  return n >= l.min && n <= l.max ? (l.fator === 1 ? n : Math.round(n * l.fator)) : null;
}

/** O valor guardado, como o campo do formulário o mostra. */
export const mostrarLimite = (nome: Limite, guardado: number): number => Math.round((100 * guardado) / LIMITES[nome].fator) / 100;

/** Todos os limites do formulário, ou o primeiro que não serve. */
export function lerLimites(campo: (nome: Limite) => unknown): { p: Record<Limite, number> } | { erro: Limite } {
  const p = {} as Record<Limite, number>;
  for (const nome of NOMES_LIMITE) {
    const n = lerLimite(nome, campo(nome));
    if (n === null) return { erro: nome };
    p[nome] = n;
  }
  return { p };
}

// ---- Outros campos do formulário -------------------------------------------------------

/** As quatro vozes de uma língua. Um id colado vale mais do que a voz escolhida na lista. */
export function lerVozes(campo: (nome: string) => unknown): { vozes: Vozes } | { erro: "voz" | "vozes_iguais" } {
  const texto = (v: unknown) => (typeof v === "string" ? v.trim() : "");
  const ids = PAPEIS.map((p) => texto(campo(`${p}_id`)) || texto(campo(p)));
  if (!ids.every((id) => VOZ.test(id))) return { erro: "voz" };
  // Com vozes iguais não se percebia quem está a falar.
  if (new Set(ids).size !== ids.length) return { erro: "vozes_iguais" };
  return { vozes: Object.fromEntries(PAPEIS.map((p, i) => [p, ids[i]])) as Vozes };
}

/** As línguas marcadas, por ordem e sem repetidas. */
export function lerLinguas(marcadas: readonly unknown[]): { linguas: LinguaConversa[] } | { erro: "linguas" | "lingua_por_preparar" } {
  if (marcadas.length === 0 || !marcadas.every(linguaConversa)) return { erro: "linguas" };
  if (!marcadas.every((l) => LINGUAS_PRONTAS.includes(l))) return { erro: "lingua_por_preparar" };
  return { linguas: LINGUAS_CONVERSA.filter((l) => marcadas.includes(l)) };
}

export function lerSegredo(nome: unknown, valor: unknown): { nome: NomeSegredo; valor: string } | null {
  const v = typeof valor === "string" ? valor.trim() : "";
  const n = NOMES_SEGREDO.find((x) => x === nome);
  return n && SEGREDO[n].test(v) ? { nome: n, valor: v } : null;
}

export function lerPergunta(v: unknown): string | null {
  const t = typeof v === "string" ? v.replace(/[\u0000-\u001f\u007f]/g, " ").trim() : "";
  return t.length >= 1 && t.length <= 300 ? t : null;
}

const emLisboa = new Intl.DateTimeFormat("sv-SE", { dateStyle: "short", timeStyle: "short", timeZone: "Europe/Lisbon" });
/** Um instante como o campo de data e hora o quer: "2026-12-24T21:56", na hora de Lisboa. */
export const paraCampo = (instante: Date): string => emLisboa.format(instante).replace(" ", "T");

/** O dia e a hora escritos (hora de Lisboa) → o instante em ISO; null se não existe ou ainda não chegou. */
export function lerQuando(v: unknown, agora = new Date()): string | null {
  if (typeof v !== "string" || !/^20\d{2}-\d{2}-\d{2}T\d{2}:\d{2}$/.test(v)) return null;
  const utc = Date.parse(`${v}Z`);
  if (Number.isNaN(utc)) return null;
  // Lisboa está em UTC ou em UTC+1: fica a que, em Lisboa, dá o que foi escrito.
  const certo = [utc - 3_600_000, utc].find((t) => paraCampo(new Date(t)) === v);
  return certo !== undefined && certo <= agora.getTime() ? new Date(certo).toISOString() : null;
}

// ---- O estado --------------------------------------------------------------------------

export type EstadoConversa = {
  ligada: boolean;
  soAdmin: boolean;
  linguas: LinguaConversa[];
  limites: Record<Limite, number>;
  treinoEm: string | null;
  vozes: Partial<Record<LinguaConversa, Vozes>>;
  /** Línguas com agente criado. */
  agentes: LinguaConversa[];
  segredos: Record<NomeSegredo, { guardado: boolean; em: string | null }>;
  /** Há agente, mas o segredo do modelo mudou: até se aplicar outra vez, não responde. */
  agentePorAtualizar: boolean;
  falta: string[];
  mes: { segundos: number; eur: number; chamadas: number };
};

const objeto = (v: unknown): Record<string, unknown> =>
  v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : {};
const instante = (v: unknown) => (typeof v === "string" && !Number.isNaN(Date.parse(v)) ? v : null);

/** O que admin_chamada() devolve, só com o que a página usa (null = não tem a forma esperada). */
export function lerEstado(bruto: unknown): EstadoConversa | null {
  const { config, segredos, falta, mes } = objeto(bruto);
  const c = objeto(config);
  const m = objeto(mes);
  if (typeof c.ligada !== "boolean" || typeof c.so_admin !== "boolean" || !Array.isArray(c.linguas) || !Array.isArray(falta)) return null;
  const limites = {} as Record<Limite, number>;
  for (const nome of NOMES_LIMITE) {
    if (typeof c[nome] !== "number") return null;
    limites[nome] = c[nome];
  }
  const vozes: EstadoConversa["vozes"] = {};
  for (const l of LINGUAS_CONVERSA) {
    const v = objeto(objeto(c.vozes)[l]);
    if (PAPEIS.every((p) => typeof v[p] === "string")) vozes[l] = Object.fromEntries(PAPEIS.map((p) => [p, v[p]])) as Vozes;
  }
  const agentes = LINGUAS_CONVERSA.filter((l) => typeof objeto(c.agentes)[l] === "string");
  return {
    ligada: c.ligada,
    soAdmin: c.so_admin,
    linguas: c.linguas.filter(linguaConversa),
    limites,
    treinoEm: instante(c.treino_excluido_em),
    vozes,
    agentes,
    segredos: Object.fromEntries(NOMES_SEGREDO.map((n) => [
      n, { guardado: objeto(segredos)[n] === true, em: instante(objeto(c.segredos_em)[n]) },
    ])) as EstadoConversa["segredos"],
    agentePorAtualizar: agentes.length > 0 && c.segredo_modelo_id === null,
    falta: falta.filter((f) => typeof f === "string"),
    mes: { segundos: Number(m.segundos) || 0, eur: Number(m.eur) || 0, chamadas: Number(m.chamadas) || 0 },
  };
}

// ---- Passos e o que falta --------------------------------------------------------------

/** Os passos da página, pela ordem em que se fazem. */
export const PASSOS = ["treino", "chave", "vozes", "agente", "ensaio", "limites", "linguas", "ligar"] as const;
export type Passo = (typeof PASSOS)[number];
export const numeroDoPasso = (p: Passo) => PASSOS.indexOf(p) + 1;

/** O que falta para se poder ligar, por ordem: os passos por fazer e, no fim, a espera pelo acerto
 *  automático (`espera`) ou algo que esta página não conhece (`outro`). */
export type Falta = "treino" | "chave" | "vozes" | "agente" | "espera" | "outro";
export function oQueFalta(e: EstadoConversa): Falta[] {
  const f = new Set<Falta>();
  for (const x of e.falta) {
    if (x === "treino" || x === "vozes") f.add(x);
    else if (x === "agentes") f.add("agente");
    else if (x === "ronda") f.add("espera");
    else if (x === "segredos") {
      if (!e.segredos.elevenlabs.guardado) f.add("chave");
      // Os outros dois cria-os o passo do agente.
      if (!e.segredos.modelo.guardado || !e.segredos.webhook.guardado) f.add("agente");
    } else f.add("outro");
  }
  if (e.agentePorAtualizar) f.add("agente");
  // O acerto automático só começa depois de haver agente: antes disso não há nada por que esperar.
  if (f.has("agente")) f.delete("espera");
  return (["treino", "chave", "vozes", "agente", "espera", "outro"] as const).filter((x) => f.has(x));
}

/** O passo que a página abre: o que foi pedido, ou o primeiro que falta, ou o de ligar (se já
 *  está ligada e não falta nada, nenhum). */
export function passoAberto(pedido: unknown, e: EstadoConversa): Passo | null {
  const p = PASSOS.find((x) => x === pedido);
  if (p) return p;
  const falta = oQueFalta(e).find((x): x is Falta & Passo => (PASSOS as readonly string[]).includes(x));
  return falta ?? (e.ligada ? null : "ligar");
}

/** Quanto do teto já se gastou, em % (um teto a zero está sempre cheio). */
export const percentagem = (usado: number, teto: number) => (teto > 0 ? Math.round((100 * usado) / teto) : 100);
/** Aos 70% do teto, a base de dados avisa os Super Admins. */
export const AVISO_PCT = 70;

// ---- Respostas -------------------------------------------------------------------------

/** O código de erro da base de dados → a chave da mensagem. */
export function erroDaBase(codigo: string | undefined): "falta" | "valor" | "sessao" | "migracao" | "falhou" {
  if (codigo === "P0001") return "falta";
  if (codigo === "22023") return "valor";
  if (codigo === "42501") return "sessao";
  return codigo === "PGRST202" ? "migracao" : "falhou";
}

export type RespostaConversa = { status: number; corpo: Record<string, unknown> | null };
/** Porque é que a função `chamada` não respondeu bem (status 0 = sem resposta a tempo). */
export function erroDaFuncao(r: RespostaConversa): "tempo" | "sessao" | "funcao" | "desligada" | "falhou" {
  if (r.status === 0) return "tempo";
  if (r.status === 401 || r.status === 403) return "sessao";
  if (r.status === 404) return "funcao";
  return r.corpo?.erro === "desligada" ? "desligada" : "falhou";
}

/** A resposta do ensaio, por quem fala: as frases dos especialistas vêm entre etiquetas (<Pneus>…</Pneus>). */
export function falasDoEnsaio(resposta: string): { quem: string | null; texto: string }[] {
  return resposta.split(/(<([A-Z][a-z]{2,20})>[^<]*<\/\2>)/)
    .flatMap((x, i, partes) => (i % 3 === 2 ? [] : [{ quem: i % 3 === 1 ? partes[i + 1] : null, texto: x.replace(/<\/?[A-Za-z]+>/g, "").trim() }]))
    .filter((f) => f.texto);
}

/** As vozes para escolher: primeiro as propostas (se estiverem na conta), depois as outras, por nome. */
const PROPOSTAS = ["Chris", "Diogo - Measured and Trustworthy", "Carlos - Radio Narrator", "Inês - Grounded and Professional"];
export function agruparVozes<V extends { nome: string }>(vozes: readonly V[]): { propostas: V[]; outras: V[] } {
  const proposta = (v: V) => PROPOSTAS.findIndex((p) => v.nome === p || (p === "Chris" && v.nome.startsWith("Chris -")));
  return {
    propostas: vozes.filter((v) => proposta(v) >= 0).sort((a, b) => proposta(a) - proposta(b)),
    outras: vozes.filter((v) => proposta(v) < 0).sort((a, b) => a.nome.localeCompare(b.nome, "pt-PT")),
  };
}
