// Estado das línguas (passo 6.7): junta o registo do site (`i18n/linguas.ts`) com o estado da
// tabela `public.linguas`, que o Super Admin muda. Sem rede (testado com node --test).
import { type Caminho, type CodigoLingua, REGISTO_LINGUAS } from "../i18n/linguas.ts";

export type LinhaLingua = { codigo: string; estado: string };
export type LinguasDisponiveis = {
  /** Caminhos do site a mostrar no seletor e no hreflang, pela ordem do registo. */
  visiveis: Caminho[];
  /** Códigos em beta ou ativos (os que se podem escolher no registo e já não se pedem). */
  codigos: Set<CodigoLingua>;
};

const DISPONIVEL = new Set(["beta", "ativa"]);

/** O que o site oferece. Com as linhas da base de dados (`null` se não respondeu), vale o
 *  estado de lá: uma língua do registo sem linha, ou "em-preparacao", fica escondida. Sem
 *  base de dados, vale o estado do registo. Uma linha sem entrada no registo (sem dicionário
 *  nem páginas legais) nunca aparece. */
export function combinar(linhas: readonly LinhaLingua[] | null): LinguasDisponiveis {
  const estado = linhas ? new Map(linhas.map((l) => [l.codigo, l.estado])) : null;
  const ok = REGISTO_LINGUAS.filter((l) => DISPONIVEL.has(estado ? estado.get(l.codigo) ?? "" : l.estado));
  return { visiveis: ok.map((l) => l.caminho), codigos: new Set(ok.map((l) => l.codigo)) };
}

/** Lê a resposta da API (lista de { codigo, estado }); `null` se não tiver esse formato. */
export function lerLinhas(dados: unknown): LinhaLingua[] | null {
  if (!Array.isArray(dados)) return null;
  const linhas: LinhaLingua[] = [];
  for (const x of dados) {
    if (!x || typeof x !== "object") return null;
    const { codigo, estado } = x as Record<string, unknown>;
    if (typeof codigo !== "string" || typeof estado !== "string") return null;
    linhas.push({ codigo, estado });
  }
  return linhas;
}
