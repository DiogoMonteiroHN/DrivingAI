// Regras de setup por categoria, jogo e pista (passo 3.1; PLANO §4.3 e §5).
//
// Os dados vêm de rules/*.yaml (convertidos por scripts/regras.py para regras_dados.ts).
// Este módulo responde a duas perguntas, sempre do lado do servidor:
//   1. `momento(contexto)`: o que se pode mudar no setup AGORA (parc fermé, exceções)?
//   2. `validarAlteracoes(...)`: das alterações propostas (pela IA de setup, 3.2), quais
//      passam? Tudo o que mexe num parâmetro fechado é REJEITADO antes de chegar ao piloto.
//
// Regras de ouro (skill regulamentos-e-parc-ferme):
// - Vale a mais restritiva entre o regulamento real e o jogo. O engenheiro nunca sugere o que
//   um engenheiro real não pudesse fazer naquele momento.
// - Falha fechada: sem regras para a categoria/ano/jogo, nada se sugere.
// - O que não está confirmado numa fonte oficial passa, mas com aviso (`confirmado: false`).

import { REGRAS } from "./regras_dados.ts";

// ---------------------------------------------------------------------------------------
// Tipos dos dados (iguais ao que scripts/regras.py valida)

export type TipoSessao =
  | "treino"
  | "qualificacao_sprint"
  | "sprint"
  | "qualificacao"
  | "corrida"
  | "contra_relogio";
export const TIPOS_SESSAO: readonly TipoSessao[] = [
  "treino", "qualificacao_sprint", "sprint", "qualificacao", "corrida", "contra_relogio",
];

export interface Parametro {
  id: string;
  grupo: string;
  campo_udp?: string;
  min?: number;
  max?: number;
  passo?: number;
}
export interface Jogo {
  jogo: string;
  nome: string;
  fonte: string;
  confirmado: boolean;
  parametros: Parametro[];
  parc_ferme: { editavel: string[]; confirmado: boolean; campo_udp?: string; infracao_udp?: number };
  setup_fixo?: { texto: string; fonte: string; confirmado: boolean };
}
export interface ItemParametro {
  parametro: string;
  confirmado: boolean;
  artigo?: string;
  nota?: string;
}
export interface Excecao {
  id: string;
  texto: string;
  parametros: string[];
  confirmado: boolean;
  artigo?: string;
}
export interface Categoria {
  categoria: string;
  ano: number;
  nome: string;
  versao: string;
  data: string;
  fonte: string;
  confirmado: boolean;
  parc_ferme: {
    artigo: string;
    confirmado: boolean;
    sessoes: TipoSessao[];
    avisar_antes_de: TipoSessao[];
    permitido: ItemParametro[];
    ajustavel_pelo_piloto: ItemParametro[];
    outros_permitidos?: { texto: string; artigo?: string }[];
    excecoes?: Excecao[];
    consequencia?: { texto: string; confirmado: boolean; artigo?: string };
  };
  velocidade_boxes_kmh?: { valor: number; confirmado: boolean; artigo?: string };
  limites_pista?: { texto: string; confirmado: boolean; artigo?: string };
}
export interface TextoConfirmado {
  texto: string;
  confirmado: boolean;
  curvas?: number[];
}
export interface LimitePista {
  curva: number;
  onde: ("entrada" | "saida" | "apice")[];
  consequencia: "aviso" | "apaga_volta" | "apaga_volta_e_seguinte";
  texto: string;
  confirmado: boolean;
}
export interface Pista {
  categoria: string;
  ano: number;
  pista: string;
  nome: string;
  jogos: Record<string, { track_id: number }>;
  fontes: { titulo: string; url: string; versao?: string; data?: string }[];
  velocidade_boxes_kmh?: { valor: number; confirmado: boolean };
  limites_pista?: LimitePista[];
  regresso_pista?: TextoConfirmado[];
  alteracoes_circuito?: TextoConfirmado[];
}
export interface DadosRegras {
  jogos: Record<string, Jogo>;
  categorias: Record<string, Categoria>;
  pistas: Record<string, Pista>;
}

// ---------------------------------------------------------------------------------------
// 1. O que se pode mudar agora

export interface Contexto {
  categoria: string;
  ano: number;
  jogo: string;
  tipo: TipoSessao;
  /** A sessão seguinte, se se souber (para avisar antes da qualificação). */
  proxima?: TipoSessao | null;
  /** O que o jogo diz (`m_parcFermeRules`); null/undefined = não se sabe. */
  parc_ferme_jogo?: boolean | null;
  /** O piloto escolheu seguir só as regras do jogo (por defeito segue o regulamento real). */
  so_regras_do_jogo?: boolean;
  /** Exceções declaradas na sessão (ex.: "mudanca_climatica"). Ids desconhecidos ignoram-se. */
  excecoes?: string[];
}

export type CodigoAviso =
  | "parc_ferme"
  | "parc_ferme_a_seguir"
  | "jogo_por_confirmar"
  | "regra_por_confirmar"
  | "excecao_por_confirmar"
  | "regras_do_jogo"
  | "outros_permitidos"
  | "consequencia";

export interface Aviso {
  codigo: CodigoAviso;
  /** Texto em PT-PT (vai para a IA e para o painel; a interface traduz pelo código). */
  texto: string;
  parametros?: string[];
  artigo?: string;
  confirmado: boolean;
}

export interface Momento {
  ok: true;
  parc_ferme: boolean;
  /** Ids dos parâmetros do jogo que se podem mudar agora. */
  livres: string[];
  /** Ids dos parâmetros fechados agora. */
  bloqueados: string[];
  avisos: Aviso[];
  /** Documentos oficiais em que a decisão se baseia (para mostrar ao piloto). */
  fontes: string[];
}
export type ErroRegras = { ok: false; erro: "sem_regras_categoria" | "sem_regras_jogo" | "contexto_invalido" };

const ordem = (ids: Iterable<string>, jogo: Jogo) => {
  const s = new Set(ids);
  return jogo.parametros.map((p) => p.id).filter((id) => s.has(id));
};

/** Um nome (parâmetro ou grupo) → ids dos parâmetros do jogo. Nomes que o jogo não tem: []. */
export function expandir(nome: string, jogo: Jogo): string[] {
  return jogo.parametros.filter((p) => p.id === nome || p.grupo === nome).map((p) => p.id);
}

export function regras(dados: DadosRegras = REGRAS) {
  return {
    categoria: (c: string, ano: number): Categoria | null =>
      Object.hasOwn(dados.categorias, `${c}/${ano}`) ? dados.categorias[`${c}/${ano}`] : null,
    jogo: (j: string): Jogo | null => (Object.hasOwn(dados.jogos, j) ? dados.jogos[j] : null),
    dados,
  };
}

export function momento(ctx: Contexto, dados: DadosRegras = REGRAS): Momento | ErroRegras {
  if (!ctx || !TIPOS_SESSAO.includes(ctx.tipo) || !Number.isInteger(ctx.ano)) {
    return { ok: false, erro: "contexto_invalido" };
  }
  const r = regras(dados);
  const cat = r.categoria(ctx.categoria, ctx.ano);
  if (!cat) return { ok: false, erro: "sem_regras_categoria" };
  const jogo = r.jogo(ctx.jogo);
  if (!jogo) return { ok: false, erro: "sem_regras_jogo" };

  const pf = cat.parc_ferme;
  const todos = jogo.parametros.map((p) => p.id);
  const avisos: Aviso[] = [];
  const fontes = new Set<string>([cat.fonte]);

  const real = pf.sessoes.includes(ctx.tipo);
  // Só as regras do jogo: o parc fermé conta se o jogo o tiver ligado — ou se não se souber
  // (falha fechada).
  const fechado = ctx.so_regras_do_jogo ? real && ctx.parc_ferme_jogo !== false : real;
  if (ctx.so_regras_do_jogo && real && ctx.parc_ferme_jogo === false) {
    avisos.push({
      codigo: "regras_do_jogo",
      texto: "Escolheste seguir só as regras do jogo, que tem o parc fermé desligado. No regulamento real o setup estaria fechado.",
      artigo: pf.artigo,
      confirmado: true,
    });
  }

  if (!fechado) {
    if (ctx.proxima && pf.avisar_antes_de.includes(ctx.proxima)) {
      avisos.push({
        codigo: "parc_ferme_a_seguir",
        texto: "A partir da próxima sessão o setup fica em parc fermé até à partida: escolhe já um compromisso entre qualificação e corrida.",
        artigo: pf.artigo,
        confirmado: pf.confirmado,
      });
    }
    return { ok: true, parc_ferme: false, livres: todos, bloqueados: [], avisos, fontes: [...fontes] };
  }

  // Parc fermé: (categoria + exceções declaradas) ∩ jogo. Com "só as regras do jogo" vale
  // só a lista do jogo.
  const doJogo = new Set(jogo.parc_ferme.editavel.flatMap((n) => expandir(n, jogo)));
  const itens = [...pf.permitido, ...pf.ajustavel_pelo_piloto];
  const daCategoria = new Set<string>();
  for (const it of itens) {
    for (const id of expandir(it.parametro, jogo)) daCategoria.add(id);
    if (!it.confirmado) {
      avisos.push({
        codigo: "regra_por_confirmar",
        texto: `Regra por confirmar no regulamento: ${it.parametro}.`,
        parametros: expandir(it.parametro, jogo),
        artigo: it.artigo,
        confirmado: false,
      });
    }
  }
  for (const id of ctx.excecoes ?? []) {
    const ex = (pf.excecoes ?? []).find((e) => e.id === id);
    if (!ex) continue;
    if (ex.confirmado) {
      for (const n of ex.parametros) for (const p of expandir(n, jogo)) daCategoria.add(p);
    } else {
      avisos.push({ codigo: "excecao_por_confirmar", texto: ex.texto, artigo: ex.artigo, confirmado: false });
    }
  }
  const livres = ctx.so_regras_do_jogo
    ? [...doJogo]
    : [...daCategoria].filter((id) => doJogo.has(id));

  avisos.unshift({
    codigo: "parc_ferme",
    texto: "Parc fermé: o setup está fechado desde a saída das boxes na qualificação até à partida. Só se pode mexer no que o regulamento deixa.",
    parametros: ordem(livres, jogo),
    artigo: pf.artigo,
    confirmado: pf.confirmado,
  });
  if (!jogo.parc_ferme.confirmado) {
    avisos.push({
      codigo: "jogo_por_confirmar",
      texto: `O que o ${jogo.nome} deixa mudar em parc fermé ainda não está confirmado: confirma no jogo antes de contar com isto.`,
      parametros: ordem(livres, jogo),
      confirmado: false,
    });
  }
  if (pf.outros_permitidos?.length) {
    avisos.push({
      codigo: "outros_permitidos",
      texto: "Também é permitido: " + pf.outros_permitidos.map((o) => o.texto).join(" "),
      confirmado: pf.confirmado,
    });
  }
  if (pf.consequencia) {
    avisos.push({
      codigo: "consequencia",
      texto: pf.consequencia.texto,
      artigo: pf.consequencia.artigo,
      confirmado: pf.consequencia.confirmado,
    });
  }
  if (jogo.parc_ferme.confirmado === false) fontes.add(jogo.fonte);

  const l = ordem(livres, jogo);
  return { ok: true, parc_ferme: true, livres: l, bloqueados: todos.filter((id) => !l.includes(id)), avisos, fontes: [...fontes] };
}

// ---------------------------------------------------------------------------------------
// 2. Validar as alterações propostas (pela IA de setup)

export interface Alteracao {
  parametro: string;
  de?: number | null;
  para: number;
  motivo: string;
}
export type MotivoRejeicao =
  | "formato"
  | "desconhecido"
  | "repetido"
  | "bloqueado"
  | "fora_dos_limites"
  | "fora_do_passo"
  | "de_diferente"
  | "sem_mudanca"
  | "a_mais";
export interface Rejeitada {
  parametro: string;
  motivo: MotivoRejeicao;
}
export interface ResultadoValidacao {
  aceites: Alteracao[];
  rejeitadas: Rejeitada[];
  /** Parâmetros aceites sem limites conhecidos no jogo (a interface pede para confirmar). */
  sem_limites: string[];
}

export const MAX_ALTERACOES = 12;
export const MAX_MOTIVO = 300;
const EPS = 1e-6;

const numero = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);

/** Limpa o motivo (texto que vem da IA): sem controlo, espaços normais, tamanho máximo. */
export function limparMotivo(t: string): string {
  // deno-lint-ignore no-control-regex
  return t.replace(/[\u0000-\u001f\u007f-\u009f\u200b-\u200f\u2028-\u202e\u2066-\u2069]/g, " ")
    .replace(/\s+/g, " ").trim().slice(0, MAX_MOTIVO);
}

/**
 * Valida as alterações contra o momento (parc fermé) e os limites do jogo.
 * `atual`: o setup atual (id → valor), se se souber; quando há, `de` tem de bater com ele.
 * Nunca lança: tudo o que não é uma alteração válida vai para `rejeitadas`.
 */
export function validarAlteracoes(
  propostas: unknown,
  m: Momento,
  jogo: Jogo,
  atual: Readonly<Record<string, number>> = {},
): ResultadoValidacao {
  const res: ResultadoValidacao = { aceites: [], rejeitadas: [], sem_limites: [] };
  if (!Array.isArray(propostas)) return res;
  const vistos = new Set<string>();
  const porId = new Map(jogo.parametros.map((p) => [p.id, p]));
  for (const x of propostas) {
    const o = (x && typeof x === "object" ? x : {}) as Record<string, unknown>;
    const id = typeof o.parametro === "string" ? o.parametro.slice(0, 40) : "?";
    const rejeita = (motivo: MotivoRejeicao) => res.rejeitadas.push({ parametro: id, motivo });
    if (typeof o.parametro !== "string" || !numero(o.para) || typeof o.motivo !== "string" ||
      !limparMotivo(o.motivo) || (o.de !== undefined && o.de !== null && !numero(o.de))) {
      rejeita("formato");
      continue;
    }
    const p = porId.get(id);
    if (!p) {
      rejeita("desconhecido");
      continue;
    }
    if (vistos.has(id)) {
      rejeita("repetido");
      continue;
    }
    vistos.add(id);
    if (!m.livres.includes(id)) {
      rejeita("bloqueado");
      continue;
    }
    const de = numero(o.de) ? o.de : Object.hasOwn(atual, id) ? atual[id] : undefined;
    if (Object.hasOwn(atual, id) && numero(o.de) && Math.abs(o.de - atual[id]) > EPS) {
      rejeita("de_diferente");
      continue;
    }
    if (de !== undefined && Math.abs(o.para - de) <= EPS) {
      rejeita("sem_mudanca");
      continue;
    }
    if (p.min !== undefined && p.max !== undefined && p.passo !== undefined) {
      if (o.para < p.min - EPS || o.para > p.max + EPS) {
        rejeita("fora_dos_limites");
        continue;
      }
      const k = (o.para - p.min) / p.passo;
      if (Math.abs(k - Math.round(k)) > 1e-4) {
        rejeita("fora_do_passo");
        continue;
      }
    } else {
      res.sem_limites.push(id);
    }
    if (res.aceites.length >= MAX_ALTERACOES) {
      rejeita("a_mais");
      continue;
    }
    res.aceites.push({ parametro: id, ...(de !== undefined ? { de } : {}), para: o.para, motivo: limparMotivo(o.motivo) });
  }
  return res;
}

// ---------------------------------------------------------------------------------------
// 3. Regras da pista (limites de pista, boxes, regresso à pista…)

export interface RegrasPista extends Pista {
  /** Velocidade nas boxes: a da pista, ou a da categoria por defeito. */
  boxes_kmh: { valor: number; confirmado: boolean; da_pista: boolean } | null;
}

/** Regras da pista pelo id que o jogo publica (ex.: F1 25 `m_trackId`), ou null. */
export function regrasDaPista(
  categoria: string,
  ano: number,
  jogo: string,
  trackId: number,
  dados: DadosRegras = REGRAS,
): RegrasPista | null {
  if (!Number.isInteger(trackId)) return null;
  const cat = regras(dados).categoria(categoria, ano);
  for (const p of Object.values(dados.pistas)) {
    if (p.categoria !== categoria || p.ano !== ano) continue;
    if (!Object.hasOwn(p.jogos, jogo) || p.jogos[jogo].track_id !== trackId) continue;
    const boxes = p.velocidade_boxes_kmh
      ? { ...p.velocidade_boxes_kmh, da_pista: true }
      : cat?.velocidade_boxes_kmh
      ? { valor: cat.velocidade_boxes_kmh.valor, confirmado: cat.velocidade_boxes_kmh.confirmado, da_pista: false }
      : null;
    return { ...p, boxes_kmh: boxes };
  }
  return null;
}
