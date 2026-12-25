// Módulos do painel (Hub → módulo → páginas). Cada módulo é um quadrado no Hub e, lá dentro,
// a barra lateral mostra só as páginas desse módulo. Os textos estão em `painel` nos
// dicionários; as cores são as da marca (docs/marca/BRAND-BOOK.md), nunca azul.

export type IdModulo = "sessoes" | "licenca" | "equipa" | "plano" | "pcs" | "admin";
export type IdPagina =
  | "sessoes" | "clips" | "progresso" | "desafios" | "desafioSemanal" | "campeonatos" | "treino" | "estilo" | "licenca" | "convites" | "avaliacao" | "paginaPublica" | "equipa" | "duelo" | "minhaEquipa" | "plano" | "beta" | "perfil" | "exportar" | "apagarConta" | "pcs" | "ligar" | "linguas"
  | "voz" | "ia" | "conversaAdmin" | "empresa" | "relatorios" | "custos" | "linguasPedidas" | "desafiosSemanais" | "campeonatosAdmin" | "voltasSuspeitas" | "avaliacoes" | "paises" | "utilizadores" | "pagamentos" | "precosAdmin" | "betaAdmin" | "recompensasAdmin" | "auditoria" | "metricas" | "extrasAdmin";
/** Cor do módulo: um dos tokens de globals.css. */
export type CorModulo = "cobre" | "roxo" | "vermelho-dado" | "verde" | "texto-2";

export type Pagina = {
  id: IdPagina;
  /** Caminho depois de /<língua>; null = ainda não existe ("em breve"). */
  caminho: string | null;
};
export type Modulo = { id: IdModulo; cor: CorModulo; paginas: Pagina[]; soAdmin?: true };

export const MODULOS: readonly Modulo[] = [
  {
    id: "sessoes",
    cor: "cobre",
    paginas: [
      { id: "sessoes", caminho: "/conta/sessoes" },
      { id: "clips", caminho: "/conta/clips" },
      { id: "progresso", caminho: "/conta/progresso" },
      { id: "desafios", caminho: "/conta/desafios" },
      { id: "desafioSemanal", caminho: "/conta/desafio-semanal" },
      { id: "campeonatos", caminho: "/conta/campeonatos" },
      { id: "treino", caminho: "/conta/treino" },
      { id: "estilo", caminho: "/conta/estilo" },
    ],
  },
  {
    id: "licenca",
    cor: "roxo",
    paginas: [
      { id: "licenca", caminho: "/conta/licenca" },
      { id: "convites", caminho: "/conta/convites" },
      { id: "avaliacao", caminho: "/conta/avaliacao" },
      { id: "paginaPublica", caminho: "/conta/pagina-publica" },
    ],
  },
  {
    id: "equipa",
    cor: "vermelho-dado",
    paginas: [
      { id: "equipa", caminho: "/conta/equipa" },
      { id: "duelo", caminho: "/conta/equipa/duelo" },
      { id: "minhaEquipa", caminho: "/conta/minha-equipa" },
    ],
  },
  { id: "plano", cor: "cobre", paginas: [{ id: "plano", caminho: "/conta/plano" }, { id: "beta", caminho: "/conta/beta" }, { id: "perfil", caminho: "/conta/perfil" }, { id: "exportar", caminho: "/conta/exportar" }, { id: "apagarConta", caminho: "/conta/apagar" }] },
  {
    id: "pcs",
    cor: "verde",
    paginas: [
      { id: "pcs", caminho: "/conta/pcs" },
      { id: "ligar", caminho: "/ligar" },
      { id: "linguas", caminho: "/conta/linguas" },
    ],
  },
  {
    id: "admin",
    cor: "texto-2",
    soAdmin: true,
    paginas: [
      { id: "voz", caminho: "/admin/voz" },
      { id: "ia", caminho: "/admin/ia" },
      { id: "conversaAdmin", caminho: "/admin/conversa" },
      { id: "empresa", caminho: "/admin/empresa" },
      { id: "relatorios", caminho: "/admin/relatorios" },
      { id: "custos", caminho: "/admin/custos" },
      { id: "extrasAdmin", caminho: "/admin/extras" },
      { id: "linguasPedidas", caminho: "/admin/linguas" },
      { id: "avaliacoes", caminho: "/admin/avaliacoes" },
      { id: "desafiosSemanais", caminho: "/admin/desafios" },
      { id: "campeonatosAdmin", caminho: "/admin/campeonatos" },
      { id: "voltasSuspeitas", caminho: "/admin/voltas-suspeitas" },
      { id: "paises", caminho: "/admin/paises" },
      { id: "utilizadores", caminho: "/admin/utilizadores" },
      { id: "pagamentos", caminho: "/admin/pagamentos" },
      { id: "precosAdmin", caminho: "/admin/precos" },
      { id: "betaAdmin", caminho: "/admin/beta" },
      { id: "recompensasAdmin", caminho: "/admin/recompensas" },
      { id: "metricas", caminho: "/admin/metricas" },
      { id: "auditoria", caminho: "/admin/auditoria" },
    ],
  },
];

/** Caminho do Hub (depois de /<língua>). */
export const CAMINHO_HUB = "/conta";

/** A primeira página que já existe (para onde leva o quadrado do Hub). */
export function entradaDoModulo(m: Modulo): string | null {
  return m.paginas.find((p) => p.caminho !== null)?.caminho ?? null;
}

/** Módulo e página de um caminho completo (/pt/conta/sessoes/123 → sessões, "sessoes").
 *  Ganha o caminho mais comprido que encaixa; o Hub e páginas fora dos módulos → null. */
export function localizar(caminho: string): { modulo: Modulo; pagina: Pagina } | null {
  const semLingua = caminho.replace(/^\/[a-z]{2}(?=\/|$)/, "") || "/";
  let melhor: { modulo: Modulo; pagina: Pagina } | null = null;
  for (const modulo of MODULOS) {
    for (const pagina of modulo.paginas) {
      const c = pagina.caminho;
      if (c === null) continue;
      if (semLingua !== c && !semLingua.startsWith(c + "/")) continue;
      if (!melhor || c.length > (melhor.pagina.caminho?.length ?? 0)) melhor = { modulo, pagina };
    }
  }
  return melhor;
}

/** Módulos que esta pessoa vê no Hub. */
export const modulosVisiveis = (superAdmin: boolean) => MODULOS.filter((m) => !m.soAdmin || superAdmin);
