// Registo das línguas do site (PLANO §4.32, passo 6.7): o único sítio do código com a lista.
// Tudo o resto (config.ts, debrief, voz no Super Admin, pedidos de línguas) lê daqui.
//
// Língua nova no site = uma entrada aqui (estado "em-preparacao") + o dicionário
// `dictionaries/<caminho>.json` + as páginas legais `legal/<caminho>.ts` (registadas em
// `legal/index.ts`). O teste `src/lib/linguas.test.ts` confirma que existem e que esta lista
// é igual à da tabela `public.linguas` criada pela migração.
//
// O estado que vale em produção é o da tabela (o Super Admin muda-o em Super Admin → Línguas);
// o daqui só se usa se a base de dados não responder. Uma língua "em-preparacao" não aparece
// no seletor, nunca é escolhida pelo browser e o registo recusa-a (a base de dados também).
//
// Só dados, sem lógica: este ficheiro é lido também pelos testes (node --test).

export type EstadoLingua = "em-preparacao" | "beta" | "ativa";

type Entrada<C extends string, K extends string> = {
  caminho: C;
  codigo: K;
  nome: string;
  estado: EstadoLingua;
  fuso: string;
  decimal: "," | ".";
  estiloEngenheiro: string;
  fraseAmostra: string;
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
    /** Como o engenheiro do debrief (IA) escreve nesta língua (instrução em inglês). */
    estiloEngenheiro:
      "European Portuguese (Portugal). Address the driver as \"tu\" (\"estás a travar\"), never gerund, never Brazilian words. Vocabulary: travar/travagem, ponto de travagem, curva, reta, corretor, subviragem/sobreviragem, volta lançada, décimas. Decimal comma (1,4 s).",
    /** Frase para comparar a voz da ElevenLabs com a gravada (Super Admin → Voz); igual à de
     *  `public/vozes/amostras/<codigo>.ogg` (Conta B). */
    fraseAmostra: "Curva 3: estás a travar na placa dos 100. Trava nos 50.",
  }),
  lingua({
    caminho: "br",
    codigo: "pt-BR",
    nome: "Português (Brasil)",
    estado: "ativa",
    fuso: "America/Sao_Paulo",
    decimal: ",",
    estiloEngenheiro:
      "Brazilian Portuguese. Address the driver as \"você\" (\"você está freando\"). Vocabulary: frear/freada, ponto de freada, curva, reta, zebra, saída de frente/de traseira, décimos. Decimal comma (1,4 s).",
    fraseAmostra: "Curva 3: você está freando na placa de 100. Freia na placa de 50.",
  }),
  lingua({
    caminho: "es",
    codigo: "es-ES",
    nome: "Español",
    estado: "ativa",
    fuso: "Europe/Madrid",
    decimal: ",",
    estiloEngenheiro:
      "Spanish from Spain. Address the driver as \"tú\" (\"estás frenando\"). Vocabulary: frenar/frenada, punto de frenada, curva, recta, piano, subviraje/sobreviraje, décimas. Decimal comma (1,4 s).",
    fraseAmostra: "Curva 3: estás frenando en el cartel de 100. Frena en el de 50.",
  }),
  lingua({
    caminho: "en",
    codigo: "en-GB",
    nome: "English",
    estado: "ativa",
    fuso: "Europe/London",
    decimal: ".",
    estiloEngenheiro:
      "British English. Short and direct. Vocabulary: brake/braking point, turn, straight, kerb, understeer/oversteer, push lap, tenths. Decimal point (1.4 s).",
    fraseAmostra: "Turn 3: you're braking at the 100 board. Brake at the 50.",
  }),
] as const;

export type EntradaLingua = (typeof REGISTO_LINGUAS)[number];
/** Caminho curto (pt, br, es, en). */
export type Caminho = EntradaLingua["caminho"];
/** Código BCP 47 (pt-PT, pt-BR, es-ES, en-GB). */
export type CodigoLingua = EntradaLingua["codigo"];
