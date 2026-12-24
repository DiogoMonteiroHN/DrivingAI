import { condicaoDe } from "./estilo.ts";
import { numerosOficiais } from "./mapa.ts";

/** Nome do carro para mostrar ao piloto. No F1 25 a app envia a categoria do jogo
 *  (`m_formula`, agent/crates/telemetry-f1/src/packets/session.rs, `Formula::car_key`): "f1" são
 *  os carros de 2026, "f1-2025" os de 2025, "f2" a F2 e "formula-<n>" o resto. Fonte dos nomes:
 *  especificação oficial da EA "Data Output from F1 25: 2026 Season Pack", v1.2. */
const F1_25: Readonly<Record<string, string>> = {
  f1: "F1 2026",
  f2: "F2",
  "f1-2025": "F1 2025",
  "formula-1": "F1 Classic",
  "formula-3": "F1 Generic",
  "formula-4": "Beta",
  "formula-6": "F1 Esports",
  "formula-8": "F1 World",
  "formula-9": "F1 Elimination",
};

/** O que muda com a língua do site (o resto são nomes do jogo). */
const TEXTOS: Readonly<Record<string, { classico: string; generico: string; categoria: string; desconhecido: string; porConfirmar: string }>> = {
  pt: { classico: "F1 clássico", generico: "F1 genérico", categoria: "Categoria {n}", desconhecido: "Carro desconhecido", porConfirmar: "Categoria por confirmar" },
  br: { classico: "F1 clássico", generico: "F1 genérico", categoria: "Categoria {n}", desconhecido: "Carro desconhecido", porConfirmar: "Categoria não confirmada" },
  es: { classico: "F1 clásico", generico: "F1 genérico", categoria: "Categoría {n}", desconhecido: "Coche desconocido", porConfirmar: "Categoría sin confirmar" },
  en: { classico: "F1 Classic", generico: "F1 Generic", categoria: "Category {n}", desconhecido: "Unknown car", porConfirmar: "Category not confirmed" },
};

/** A app soube que carro era? Com "carro:?" duas sessões iguais podem ser de carros diferentes. */
export const carroConhecido = (carro: string): boolean => carro !== "carro:?";

/** Sabe-se a categoria do carro? No F1 25, até à app 0.2.1 todas as sessões ficaram como "f1", mesmo
 *  as de F2 ou do carro de 2025. As outras chaves só existem desde a 0.2.2; um "f1" da 0.2.2
 *  reconhece-se pela marca dos números oficiais das curvas, que nasceu com ela. */
export const categoriaConfirmada = (jogo: string, carro: string, condicoes: unknown): boolean =>
  jogo !== "f1-25" || (carroConhecido(carro) && (carro !== "f1" || numerosOficiais(jogo, condicoes)));

/** Nome da categoria do F1 25 na língua do site; null se não for um carro do F1 25. */
export function nomeCarro(carro: string, lang = "en", jogo = "f1-25"): string | null {
  if (jogo !== "f1-25") return null;
  const t = TEXTOS[lang] ?? TEXTOS.en;
  if (!carroConhecido(carro)) return t.desconhecido;
  if (carro === "formula-1") return t.classico;
  if (carro === "formula-3") return t.generico;
  if (Object.hasOwn(F1_25, carro)) return F1_25[carro];
  const m = /^formula-(\d{1,3})$/.exec(carro);
  return m ? t.categoria.replace("{n}", m[1]) : null;
}

/** O mesmo para uma sessão do piloto: null quando não se sabe a categoria (`categoriaConfirmada`), para
 *  não chamar "F1 2026" a uma sessão antiga que pode ter sido de F2. */
export function nomeCarroDaSessao(s: { jogo: string; carro: string; condicoes: unknown }, lang = "en"): string | null {
  return carroConhecido(s.carro) && !categoriaConfirmada(s.jogo, s.carro, s.condicoes) ? null : nomeCarro(s.carro, lang, s.jogo);
}

/** "f2" → "F2"; o carro dos outros jogos fica como a app o envia. */
export function rotuloCarro(carro: string, lang = "en", jogo = "f1-25"): string {
  return nomeCarro(carro, lang, jogo) ?? carro;
}

/** O carro numa tabela que os separa: um "f1" sem a categoria confirmada (`certa`) di-lo, em vez de
 *  "F1 2026". Null como em `nomeCarro` (outros jogos). */
export function nomeCarroCerto(carro: string, certa: boolean, lang = "en", jogo = "f1-25"): string | null {
  const porConfirmar = !certa && carroConhecido(carro) && !categoriaConfirmada(jogo, carro, null);
  return porConfirmar ? (TEXTOS[lang] ?? TEXTOS.en).porConfirmar : nomeCarro(carro, lang, jogo);
}

type SessaoCarro = { created_at: string; jogo: string; pista: string; carro: string; condicoes: unknown };
/** Uma linha que junta várias sessões. Sem `condicao`: as de todas as condições. `desde`: só conta as
 *  sessões a partir desse dia. */
type LinhaCarro = { jogo?: string; pista: string; carro: string; condicao?: string; desde?: string };
export type CategoriaCerta = (l: LinhaCarro) => boolean;

/** A categoria de uma linha só é certa se o for em todas as sessões dela. `sessoes`: pelo menos todas as
 *  que não têm a categoria confirmada. */
export function categoriaCertaPor(sessoes: SessaoCarro[]): CategoriaCerta {
  const chave = (l: LinhaCarro) => JSON.stringify([l.jogo ?? "f1-25", l.pista, l.carro, l.condicao ?? null]);
  // De cada linha, a data da última sessão por confirmar.
  const ultima = new Map<string, string>();
  for (const s of sessoes) {
    if (categoriaConfirmada(s.jogo, s.carro, s.condicoes)) continue;
    for (const k of [chave({ ...s, condicao: undefined }), chave({ ...s, condicao: condicaoDe(s.condicoes) ?? "desconhecida" })]) {
      if (s.created_at > (ultima.get(k) ?? "")) ultima.set(k, s.created_at);
    }
  }
  return (l) => {
    const u = ultima.get(chave(l));
    return !u || (!!l.desde && u < l.desde);
  };
}

/** Se uma tabela tem de dizer o carro: há mais de um, ou o único é uma categoria do F1 25 que
 *  não é o F1 de 2026 (quem só anda de F2 tem de o ver escrito). */
export function dizerCarro(carros: string[]): boolean {
  const unicos = new Set(carros);
  return unicos.size > 1 || [...unicos].some((c) => c !== "f1" && nomeCarro(c) !== null);
}

/** Um carro do F1 25 com as chaves da app (as mesmas de `carro_publico` na base de dados). */
export function carroF1Valido(v: unknown): v is string {
  return typeof v === "string" && /^(f1|f1-2025|f2|formula-(0|[1-9]\d{0,2}))$/.test(v);
}

/** As categorias do F1 25 com nome (para as listas de escolha), o F1 de 2026 primeiro. */
export function carrosF1(lang = "en"): { id: string; nome: string }[] {
  return Object.keys(F1_25).map((id) => ({ id, nome: rotuloCarro(id, lang) }));
}
