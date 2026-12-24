/** Sugestões do engenheiro de setup (passo 3.2). A IA corre na função do Supabase
 *  `setup-engenheiro`, que já só deixa passar o que as regras permitem; aqui só se lê o
 *  resultado (da função ou da tabela `setup_sugestoes`) sem confiar no formato. */

/** As sugestões com IA ficam "em breve" por decisão do Diogo (24/12): a função
 *  `setup-engenheiro` não está publicada. Enquanto for `false`, a página diz que está em
 *  preparação, não mostra o botão e o servidor não faz o pedido. Passar a `true` só no PR
 *  que publica a função. */
export const SETUP_IA_ABERTO: boolean = false;

export type AlteracaoIa = { parametro: string; de: number | null; para: number; motivo: string };
export type ResultadoSetupIa = {
  resumo: string;
  aceites: AlteracaoIa[];
  /** Quantas sugestões da IA ficaram de fora por causa das regras ou de valores que não
   *  existem no jogo (as outras rejeitadas — repetidas, a mais, sem mudança — não contam). */
  rejeitadas: number;
  /** Códigos dos avisos das regras (parc_ferme, regra_por_confirmar…), sem repetidos. */
  avisosRegras: string[];
  avisos: string[];
  parcFerme: boolean;
  /** Quantos parâmetros a IA podia mudar (0 = ainda sem valores conhecidos no jogo). */
  sugeriveis: number;
  voltaDoSetup: number | null;
  /** Para que sessão foi pedido (treino, qualificacao, sprint, corrida, contra_relogio). */
  para: string | null;
};

/** As sessões que o piloto pode escolher como destino do setup (ids das regras). */
export const PARA = ["treino", "qualificacao", "qualificacao_iniciada", "sprint", "corrida", "contra_relogio"] as const;
/** Motivos de rejeição que vêm das regras ou dos valores do jogo. */
const POR_REGRAS = new Set(["bloqueado", "fora_dos_limites", "fora_do_passo", "sem_limites"]);

const MAX = 48;
const texto = (v: unknown, max: number) => (typeof v === "string" ? v.slice(0, max) : "");
const num = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);

/** Lê um resultado (da função ou da base de dados). Formato estragado: null. */
export function lerResultado(v: unknown): ResultadoSetupIa | null {
  if (!v || typeof v !== "object" || Array.isArray(v)) return null;
  const o = v as Record<string, unknown>;
  if (!Array.isArray(o.aceites) || !Array.isArray(o.sugeriveis)) return null;
  const aceites: AlteracaoIa[] = [];
  for (const x of o.aceites.slice(0, MAX)) {
    if (!x || typeof x !== "object") continue;
    const a = x as Record<string, unknown>;
    if (typeof a.parametro !== "string" || !/^[a-z_]{1,40}$/.test(a.parametro) || !num(a.para)) continue;
    aceites.push({ parametro: a.parametro, de: num(a.de) ? a.de : null, para: a.para, motivo: texto(a.motivo, 300) });
  }
  const codigos = Array.isArray(o.avisos_regras)
    ? o.avisos_regras.flatMap((a) =>
      a && typeof a === "object" && typeof (a as { codigo?: unknown }).codigo === "string"
        ? [(a as { codigo: string }).codigo.slice(0, 40)]
        : []
    )
    : [];
  return {
    resumo: texto(o.resumo, 600),
    aceites,
    rejeitadas: Array.isArray(o.rejeitadas)
      ? Math.min(o.rejeitadas.filter((x) => x && typeof x === "object" && POR_REGRAS.has((x as { motivo?: unknown }).motivo as string)).length, MAX)
      : 0,
    avisosRegras: [...new Set(codigos)].slice(0, 10),
    avisos: Array.isArray(o.avisos) ? o.avisos.filter((x): x is string => typeof x === "string").map((x) => x.slice(0, 300)).slice(0, 5) : [],
    parcFerme: o.parc_ferme === true,
    sugeriveis: o.sugeriveis.length,
    voltaDoSetup: Number.isInteger(o.volta_do_setup) ? (o.volta_do_setup as number) : null,
    para: paraDe(o.contexto),
  };
}

function paraDe(c: unknown): string | null {
  const p = c && typeof c === "object" ? (c as { para?: unknown }).para : null;
  return typeof p === "string" && (PARA as readonly string[]).includes(p) ? p : null;
}

/** Pressões dos pneus (ids das regras) → a roda no dicionário da biblioteca. */
const RODA: Record<string, string> = {
  pressao_pneu_frente_esq: "fe",
  pressao_pneu_frente_dir: "fd",
  pressao_pneu_tras_esq: "te",
  pressao_pneu_tras_dir: "td",
};

/** O nome de um parâmetro na língua do site (os nomes da biblioteca; desconhecido: o id). */
export function nomeParametro(id: string, nomes: Record<string, string>): string {
  if (Object.hasOwn(RODA, id)) {
    const roda = nomes[RODA[id]];
    return nomes.pneus_psi && roda ? `${nomes.pneus_psi}, ${roda}` : id;
  }
  return Object.hasOwn(nomes, id) ? nomes[id] : id;
}

/** Um número do setup com o separador decimal da língua. */
export function valorSetup(v: number | null, sep: string): string {
  if (v === null) return "—";
  return String(Math.round(v * 1000) / 1000).replace(".", sep);
}
