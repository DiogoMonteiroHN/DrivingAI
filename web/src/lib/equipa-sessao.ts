// "A tua equipa" na página da sessão (passo 3.5): o que cada especialista da equipa virtual
// viu e disse, como a app o guardou no fim da sessão (tabela `sessao_equipa`). As frases vêm
// como ids de pedaços de voz e mostram-se na língua de quem lê (lib/frases-voz/<código>.json,
// gerados de agent/voice/catalog por scripts/voz/frases_web.py).
//
// Só funções puras: este ficheiro é lido pelos testes (node --test).

/** Os especialistas, pela ordem do painel da app (`Specialist::TEAM` no agente). */
export const ESPECIALISTAS = [
  "performance", "spotter", "diretor", "pneus", "energia", "estratega", "meteorologia", "setup", "sistemas",
] as const;
export type IdEspecialista = (typeof ESPECIALISTAS)[number];

export type LinhaEquipa = {
  id: IdEspecialista;
  observacoes: number;
  ditas: number;
  ultima: string[];
  importante: string[];
};

const MAX_CONTAGEM = 100_000;
const MAX_PEDACOS = 12;
const PEDACO = /^[a-z0-9._]{1,60}$/;
const CHAVES = ["id", "observacoes", "ditas", "ultima", "importante"];

const contagem = (x: unknown): x is number => Number.isInteger(x) && (x as number) >= 0 && (x as number) <= MAX_CONTAGEM;
const pedacos = (x: unknown): x is string[] =>
  Array.isArray(x) && x.length <= MAX_PEDACOS && x.every((p) => typeof p === "string" && PEDACO.test(p));

/** Lê o resumo guardado (as mesmas regras da base de dados, `sessao_equipa_ok`), pela ordem do
 *  painel. Formato estranho: null (a página não mostra o cartão). */
export function lerEquipa(resumo: unknown): LinhaEquipa[] | null {
  if (!resumo || typeof resumo !== "object" || Array.isArray(resumo)) return null;
  const lista = (resumo as Record<string, unknown>).especialistas;
  if (!Array.isArray(lista) || lista.length === 0 || lista.length > ESPECIALISTAS.length) return null;
  const vistos = new Set<string>();
  const linhas: LinhaEquipa[] = [];
  for (const e of lista) {
    if (!e || typeof e !== "object" || Array.isArray(e)) return null;
    const o = e as Record<string, unknown>;
    if (Object.keys(o).length !== CHAVES.length || !CHAVES.every((k) => k in o)) return null;
    const id = o.id;
    if (typeof id !== "string" || !(ESPECIALISTAS as readonly string[]).includes(id) || vistos.has(id)) return null;
    if (!contagem(o.observacoes) || !contagem(o.ditas) || o.ditas > o.observacoes) return null;
    if (!pedacos(o.ultima) || !pedacos(o.importante)) return null;
    vistos.add(id);
    linhas.push({ id: id as IdEspecialista, observacoes: o.observacoes, ditas: o.ditas, ultima: o.ultima, importante: o.importante });
  }
  return linhas.sort((a, b) => ESPECIALISTAS.indexOf(a.id) - ESPECIALISTAS.indexOf(b.id));
}

/** A frase em texto, juntando os pedaços na língua pedida. Sem pedaços, ou com algum que o
 *  catálogo não tem (versões diferentes da app e do site): null, nunca meia frase. */
export function frase(ids: string[], frases: Record<string, string>): string | null {
  if (ids.length === 0) return null;
  const partes = ids.map((id) => (Object.hasOwn(frases, id) ? frases[id] : null));
  if (partes.some((p) => p === null)) return null;
  const texto = partes.join(" ").replace(/\s+/g, " ").trim();
  return texto ? texto.charAt(0).toUpperCase() + texto.slice(1) : null;
}
