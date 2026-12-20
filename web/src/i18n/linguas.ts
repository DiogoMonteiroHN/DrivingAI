// Registo das línguas do site (PLANO §4.32, passo 6.7): o único sítio do código com a lista.
// Tudo o resto (config.ts, debrief, voz no Super Admin, pedidos de línguas) lê daqui.
//
// Língua nova no site = uma entrada aqui (estado "em-preparacao") + o dicionário
// `dictionaries/<caminho>.json` + as páginas legais `legal/<caminho>.ts` (registadas em
// `legal/index.ts`) + o estilo do engenheiro do debrief (`lib/debrief.ts`, ESTILO) e a frase
// da amostra da voz (`lib/voz-admin.ts`, FRASE_AMOSTRA): sem eles o site não compila. Estes
// dois ficam fora daqui porque este ficheiro também vai para o browser. O teste `src/lib/linguas.test.ts` confirma que existem e que esta lista
// é igual à da tabela `public.linguas` criada pela migração.
//
// O estado que vale em produção é o da tabela (o Super Admin muda-o em Super Admin → Línguas):
// o seletor, o hreflang, o registo e os pedidos seguem-no. O daqui vale se a base de dados não
// responder e, sempre, na escolha automática pelo Accept-Language (src/proxy.ts não pergunta à
// base de dados): mudar o estado só na tabela não muda essa escolha.
//
// Só dados: este ficheiro é lido também pelos testes (node --test) e pelo browser.

export type EstadoLingua = "em-preparacao" | "beta" | "ativa";

type Entrada<C extends string, K extends string> = {
  caminho: C;
  codigo: K;
  nome: string;
  estado: EstadoLingua;
  fuso: string;
  decimal: "," | ".";
};
/** Mantém o caminho e o código exatos (para os tipos) e o estado como qualquer estado. */
const lingua = <C extends string, K extends string>(e: Entrada<C, K>) => e;

export const REGISTO_LINGUAS = [
  lingua({
    /** Caminho curto do site (/pt): duas letras minúsculas, único. */
    caminho: "pt",
    /** Código BCP 47 com país (<html lang>, hreflang, base de dados, voz). */
    codigo: "pt-PT",
    /** Nome na própria língua (seletor). */
    nome: "Português (Portugal)",
    estado: "ativa",
    /** Fuso horário das datas mostradas nesta língua. */
    fuso: "Europe/Lisbon",
    /** Separador decimal dos tempos (1:23,456). */
    decimal: ",",
  }),
  lingua({
    caminho: "br",
    codigo: "pt-BR",
    nome: "Português (Brasil)",
    estado: "ativa",
    fuso: "America/Sao_Paulo",
    decimal: ",",
  }),
  lingua({
    caminho: "es",
    codigo: "es-ES",
    nome: "Español",
    estado: "ativa",
    fuso: "Europe/Madrid",
    decimal: ",",
  }),
  lingua({
    caminho: "en",
    codigo: "en-GB",
    nome: "English",
    estado: "ativa",
    fuso: "Europe/London",
    decimal: ".",
  }),
] as const;

export type EntradaLingua = (typeof REGISTO_LINGUAS)[number];
/** Caminho curto (pt, br, es, en). */
export type Caminho = EntradaLingua["caminho"];
/** Código BCP 47 (pt-PT, pt-BR, es-ES, en-GB). */
export type CodigoLingua = EntradaLingua["codigo"];
