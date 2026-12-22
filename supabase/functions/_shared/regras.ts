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
  /** De onde vêm os limites: medidos no jogo (no YAML), ou só os valores observados nos
   *  setups reais (provisórios, `valoresObservados`). */
  limites?: "medidos" | "observados";
  /** Com `limites: "observados"`: os únicos valores que se podem sugerir. */
  valores?: number[];
}
export interface Jogo {
  jogo: string;
  nome: string;
  fonte: string;
  confirmado: boolean;
  parametros: Parametro[];
  parc_ferme: { editavel: string[]; confirmado: boolean; campo_udp?: string; infracao_udp?: number };
  setup_fixo?: { texto: string; fonte: string; confirmado: boolean };
  /** O que o jogo faz diferente do regulamento real (confirmado só com fonte oficial). */
  diferencas?: { texto: string; confirmado: boolean; fonte?: string }[];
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
export type Classe = "hypercar" | "lmp2" | "lmgt3";
export interface RegraTexto {
  texto: string;
  confirmado: boolean;
  artigo?: string;
}
/** Pneus de piso seco por carro e classe (ex.: WEC Art. 6.5.4). São pneus, não jogos. */
export interface PneusClasse {
  classe: Classe;
  treinos_livres: number;
  hyperpole: number;
  /** Qualificação + corrida, pela duração da corrida (horas). */
  qualificacao_e_corrida: { horas: number; pneus: number }[];
  confirmado: boolean;
}
export interface PressaoCamberProva {
  prova: string;
  classe: Classe;
  documento: string;
  data: string;
  /** Mínimo de pressão estabilizada (pneu quente), slick, frente e trás. */
  slick_min_bar?: number;
  /** Mínimo de pressão a frio, pneu de chuva. */
  chuva_min_bar_frio?: number;
  /** Camber estático: `min` é o mais negativo permitido. */
  camber_frente_graus?: { min: number; max: number };
  camber_tras_graus?: { min: number; max: number };
  nota?: string;
  confirmado: boolean;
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
    outros_permitidos?: { texto: string; artigo?: string; confirmado?: boolean }[];
    excecoes?: Excecao[];
    consequencia?: { texto: string; confirmado: boolean; artigo?: string };
    /** O texto do aviso de parc fermé desta categoria (sem ele: o da F1). */
    texto?: string;
    /** Termina antes da corrida (WEC: quando o Race Control o levanta): aviso `parc_ferme_temporario`. */
    temporario?: boolean;
  };
  pneus?: {
    artigo: string;
    fonte: string;
    data: string;
    confirmado: boolean;
    classes: PneusClasse[];
    por_confirmar?: { classe: Classe; texto: string }[];
    regras?: RegraTexto[];
  };
  pressao_camber?: { artigo: string; confirmado: boolean; provas: PressaoCamberProva[]; regras?: RegraTexto[] };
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
  /** Vazia: a fonte não diz onde na curva (vale a curva toda). */
  onde: ("entrada" | "saida" | "apice")[];
  /** Sem ela vale em todas as sessões; com ela, só nestes tipos de sessão. */
  sessoes?: TipoSessao[];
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
  /** Sem ele: fim de semana normal (Secção B). Sprint: há Sprint Qualifying e Sprint. */
  fim_de_semana?: { formato: "normal" | "sprint"; confirmado: boolean };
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
  | "parc_ferme_temporario"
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
  /** O jogo destas regras (as alterações validam-se contra o mesmo jogo). */
  jogo: string;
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

/** O contexto tem os tipos certos (vem de fora: nada de "false" em texto a abrir o setup). */
export function contextoValido(c: unknown): c is Contexto {
  if (!c || typeof c !== "object" || Array.isArray(c)) return false;
  const x = c as Record<string, unknown>;
  const tipo = (v: unknown) => typeof v === "string" && (TIPOS_SESSAO as readonly string[]).includes(v);
  const opcionalBool = (v: unknown) => v === undefined || v === null || typeof v === "boolean";
  return typeof x.categoria === "string" && typeof x.jogo === "string" && Number.isInteger(x.ano) &&
    tipo(x.tipo) && (x.proxima === undefined || x.proxima === null || tipo(x.proxima)) &&
    opcionalBool(x.parc_ferme_jogo) && (x.so_regras_do_jogo === undefined || typeof x.so_regras_do_jogo === "boolean") &&
    (x.excecoes === undefined ||
      (Array.isArray(x.excecoes) && x.excecoes.length <= 10 && x.excecoes.every((e) => typeof e === "string")));
}

export function momento(ctx: Contexto, dados: DadosRegras = REGRAS): Momento | ErroRegras {
  // Falha fechada: um contexto com tipos errados não abre nada.
  if (!contextoValido(ctx)) return { ok: false, erro: "contexto_invalido" };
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
    return { ok: true, jogo: ctx.jogo, parc_ferme: false, livres: todos, bloqueados: [], avisos, fontes: [...fontes] };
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
    codigo: pf.temporario ? "parc_ferme_temporario" : "parc_ferme",
    texto: pf.texto ??
      "Parc fermé: o setup está fechado desde a saída das boxes na qualificação até à partida. Só se pode mexer no que o regulamento deixa.",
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
      confirmado: pf.confirmado && pf.outros_permitidos.every((o) => o.confirmado !== false),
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
  return { ok: true, jogo: ctx.jogo, parc_ferme: true, livres: l, bloqueados: todos.filter((id) => !l.includes(id)), avisos, fontes: [...fontes] };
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
  | "sem_limites"
  | "atual_invalido"
  | "momento_invalido"
  | "a_mais";
export interface Rejeitada {
  parametro: string;
  motivo: MotivoRejeicao;
}
export interface ResultadoValidacao {
  aceites: Alteracao[];
  rejeitadas: Rejeitada[];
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

/** As pressões dos pneus como a app as grava (`pneus_psi`) → ids das regras. */
const PNEUS: Record<string, string> = {
  te: "pressao_pneu_tras_esq",
  td: "pressao_pneu_tras_dir",
  fe: "pressao_pneu_frente_esq",
  fd: "pressao_pneu_frente_dir",
};

/**
 * O setup que a app grava com cada volta (`lap_setups.setup`, ver agent/app/src/voltas.rs) com
 * os ids das regras: as pressões chegam como `pneus_psi: {te, td, fe, fd}` (trás esq., trás
 * dir., frente esq., frente dir.). Um valor que não é um número finito fica NaN: assim o
 * `de` desse parâmetro não passa sem verificação.
 */
export function setupDaApp(v: unknown): Record<string, number> {
  const out: Record<string, number> = {};
  if (!v || typeof v !== "object" || Array.isArray(v)) return out;
  const o = v as Record<string, unknown>;
  for (const [k, x] of Object.entries(o)) {
    if (k === "pneus_psi" && x && typeof x === "object" && !Array.isArray(x)) {
      for (const [r, y] of Object.entries(x as Record<string, unknown>)) {
        // Estragado fica NaN (não desaparece): `validarAlteracoes` rejeita-o ("atual_invalido").
        if (Object.hasOwn(PNEUS, r)) out[PNEUS[r]] = numero(y) ? y : NaN;
      }
    } else if (k === "pneus_psi") {
      for (const id of Object.values(PNEUS)) out[id] = NaN;
    } else {
      out[k] = numero(x) ? x : NaN;
    }
  }
  return out;
}

/** Os nomes do setup da app → ids das regras (os sub-valores das pressões, "pneus_psi.fe"). */
const PNEUS_APP: Record<string, string> = Object.fromEntries(
  Object.entries(PNEUS).map(([sub, id]) => [`pneus_psi.${sub}`, id]),
);
/** Fora dos valores observados: o combustível (não se sabe se a app envia o do setup ou o do
 *  carro agora) e as pressões com o nome das regras (só chegam por `pneus_psi`). */
const FORA_DOS_OBSERVADOS = new Set(["combustivel", ...Object.values(PNEUS_APP)]);
const MAX_VALORES = 200;

/**
 * Valores provisórios a partir dos setups reais (`valores_setup_observados` na base de dados,
 * que só o servidor pode chamar: os valores que pelo menos 5 contas usaram, do mesmo jogo,
 * carro e época — quem chama tem de pedir os do jogo, carro e época do pedido). Só para
 * parâmetros sem nenhum limite medido no jogo. Decisão do Diogo (20/12): até se medirem, a IA
 * só pode sugerir valores que existem no jogo. Linhas estragadas ficam de fora.
 */
export function valoresObservados(jogo: Jogo, linhas: unknown): Jogo {
  // numeric pode chegar em texto: só a forma decimal simples (nada de "0x10" nem "1e5").
  const num = (v: unknown) =>
    typeof v === "number" ? v : typeof v === "string" && /^-?\d{1,6}(\.\d{1,6})?$/.test(v) ? Number(v) : NaN;
  const vistos = new Map<string, number[]>();
  for (const x of Array.isArray(linhas) ? linhas.slice(0, 200) : []) {
    if (!x || typeof x !== "object") continue;
    const o = x as Record<string, unknown>;
    if (typeof o.valor !== "string" || FORA_DOS_OBSERVADOS.has(o.valor) || !Array.isArray(o.valores)) continue;
    const id = Object.hasOwn(PNEUS_APP, o.valor) ? PNEUS_APP[o.valor] : o.valor;
    const vs = [...new Set(o.valores.slice(0, MAX_VALORES).map(num).filter(Number.isFinite))].sort((a, b) => a - b);
    if (vs.length >= 2) vistos.set(id, vs);
  }
  return {
    ...jogo,
    parametros: jogo.parametros.map((p) => {
      // Qualquer limite medido manda (mesmo incompleto): nunca se alarga com o observado.
      if (p.min !== undefined || p.max !== undefined || p.passo !== undefined) return { ...p, limites: "medidos" as const };
      const v = vistos.get(p.id);
      return v ? { ...p, limites: "observados" as const, valores: v } : { ...p };
    }),
  };
}

/**
 * Valida as alterações contra o momento (parc fermé) e os limites do jogo.
 * `atual`: o setup atual (id → valor, ver `setupDaApp`), se se souber; quando há, `de` tem de
 * bater com ele. Falha fechada: sem um momento válido do mesmo jogo, sem limites medidos no
 * jogo ou com o valor atual estragado, a alteração é rejeitada.
 * Nunca lança: tudo o que não é uma alteração válida vai para `rejeitadas`.
 */
export function validarAlteracoes(
  propostas: unknown,
  m: Momento | ErroRegras | null | undefined,
  jogo: Jogo,
  atual: Readonly<Record<string, unknown>> = {},
): ResultadoValidacao {
  const res: ResultadoValidacao = { aceites: [], rejeitadas: [] };
  if (!Array.isArray(propostas)) return res;
  const momentoOk = !!m && typeof m === "object" && m.ok === true && Array.isArray(m.livres) &&
    !!jogo && m.jogo === jogo.jogo;
  if (!momentoOk) {
    for (const x of propostas.slice(0, MAX_ALTERACOES * 4)) {
      const o = (x && typeof x === "object" ? x : {}) as Record<string, unknown>;
      res.rejeitadas.push({ parametro: typeof o.parametro === "string" ? o.parametro.slice(0, 40) : "?", motivo: "momento_invalido" });
    }
    return res;
  }
  const livres = (m as Momento).livres;
  // Teto ao trabalho: o resto da lista nem se lê.
  const lidas: unknown[] = propostas.slice(0, MAX_ALTERACOES * 4);
  const vistos = new Set<string>();
  const porId = new Map(jogo.parametros.map((p) => [p.id, p]));
  for (const x of lidas) {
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
    if (!livres.includes(id)) {
      rejeita("bloqueado");
      continue;
    }
    // O setup atual vem de fora: um valor estragado não pode deixar passar o `de`.
    const temAtual = Object.hasOwn(atual, id);
    const valorAtual = temAtual ? atual[id] : undefined;
    if (temAtual && !numero(valorAtual)) {
      rejeita("atual_invalido");
      continue;
    }
    const de = numero(o.de) ? o.de : numero(valorAtual) ? valorAtual : undefined;
    if (numero(valorAtual) && numero(o.de) && Math.abs(o.de - valorAtual) > EPS) {
      rejeita("de_diferente");
      continue;
    }
    if (de !== undefined && Math.abs(o.para - de) <= EPS) {
      rejeita("sem_mudanca");
      continue;
    }
    if (p.limites === "observados" && Array.isArray(p.valores) && p.valores.length > 0) {
      // Provisório: só valores que várias contas já usaram no jogo.
      const para = o.para as number; // já verificado como número finito
      if (!p.valores.some((v) => Math.abs(v - para) <= EPS)) {
        rejeita("fora_dos_limites");
        continue;
      }
    } else if (p.min !== undefined && p.max !== undefined && p.passo !== undefined) {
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
      // Limites ainda não medidos no jogo: não se sabe se o valor existe (falha fechada).
      rejeita("sem_limites");
      continue;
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
// 3. Pneus por classe (alocação, pressões e camber mínimos por prova)

export interface PneusDaClasse {
  /** A alocação de pneus secos da classe, ou null se não está confirmada. */
  alocacao: PneusClasse | null;
  /** Porque não há números (ex.: LMP2 fora do regulamento do campeonato). */
  por_confirmar: string[];
  /** Mínimos de pressão e camber por prova (só os confirmados têm números). */
  provas: PressaoCamberProva[];
  regras: RegraTexto[];
  fontes: string[];
}

/** O que o regulamento diz dos pneus de uma classe, ou null sem regras de pneus para ela. */
export function pneusDaClasse(categoria: string, ano: number, classe: string, dados: DadosRegras = REGRAS): PneusDaClasse | null {
  const cat = regras(dados).categoria(categoria, ano);
  if (!cat || (!cat.pneus && !cat.pressao_camber)) return null;
  const alocacao = cat.pneus?.classes.find((c) => c.classe === classe && c.confirmado) ?? null;
  const por_confirmar = (cat.pneus?.por_confirmar ?? []).filter((x) => x.classe === classe).map((x) => x.texto);
  const provas = (cat.pressao_camber?.provas ?? []).filter((x) => x.classe === classe);
  if (!alocacao && por_confirmar.length === 0 && provas.length === 0) return null;
  // As regras gerais de pneus só valem para uma classe que o regulamento cobre (com alocação
  // confirmada): uma classe fora dele (LMP2 no WEC) não recebe regras como se fossem dela.
  const coberta = alocacao !== null;
  const fontes = new Set<string>();
  if (cat.pneus && (coberta || por_confirmar.length)) fontes.add(cat.pneus.fonte);
  for (const p of provas) fontes.add(p.documento);
  if (cat.pressao_camber && provas.length) fontes.add(cat.fonte);
  return {
    alocacao,
    por_confirmar,
    provas,
    regras: coberta ? [...(cat.pneus?.regras ?? []), ...(cat.pressao_camber?.regras ?? [])] : [],
    fontes: [...fontes],
  };
}

// ---------------------------------------------------------------------------------------
// 4. Regras da pista (limites de pista, boxes, regresso à pista…)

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
      // O valor por defeito da categoria: a pista pode mudá-lo (Competition Notes), por isso
      // não conta como confirmado para esta pista.
      ? { valor: cat.velocidade_boxes_kmh.valor, confirmado: false, da_pista: false }
      : null;
    return { ...p, boxes_kmh: boxes };
  }
  return null;
}
