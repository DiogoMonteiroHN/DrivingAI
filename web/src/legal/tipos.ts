/** Páginas legais (passo 4.6): Termos, Privacidade e Cookies, nas 4 línguas.
 *  Os campos {EMPRESA}, {NIF}, {MORADA}, {TELEFONE}, {EMAIL}, {EMAIL_PRIVACIDADE} e {RAL} vêm dos dados
 *  da empresa (Super Admin); enquanto faltarem, aparece um marcador visível ([NOME DA
 *  EMPRESA], …). */

/** Um parágrafo, ou uma lista (array de itens). */
export type Bloco = string | string[];
export type Secao = { t: string; p: Bloco[] };
export type Documento = { titulo: string; resumo: string; secoes: Secao[] };
export type TextosLegais = {
  termos: Documento;
  privacidade: Documento;
  cookies: Documento;
  versao: string;
  /** O que mudou em VERSAO_LEGAL, numa frase: lê-a quem tem de voltar a aceitar (/aceitar-termos). */
  mudou: string;
  /** Marcadores para os campos ainda por preencher. */
  marcadores: Record<CampoEmpresa, string>;
  /** Ligações entre as páginas e no rodapé. */
  nav: { termos: string; privacidade: string; cookies: string; rotulo: string };
};

export const CAMPOS_EMPRESA = ["EMPRESA", "NIF", "MORADA", "TELEFONE", "EMAIL", "EMAIL_PRIVACIDADE", "RAL"] as const;
export type CampoEmpresa = (typeof CAMPOS_EMPRESA)[number];
export type DadosEmpresa = Partial<Record<CampoEmpresa, string>>;

/** Versão dos textos (data). Muda quando os Termos ou a Privacidade mudam de forma importante;
 *  é a que fica guardada na conta de quem aceita, e quem tem outra volta a aceitar ao entrar.
 *  Ao mudá-la, escrever também `mudou` nas 4 línguas. O servidor só guarda os extras da volta de
 *  quem aceitou a versão de `extras_versao_minima()` (supabase/migrations) ou uma mais nova. */
export const VERSAO_LEGAL = "2026-12-27";

/** A versão dos textos que diz ao piloto que os números já calculados do carro dele (combustível,
 *  bateria, pneus, travões) vão para a IA e para a voz (docs/CHAMADA.md, 6.2). null: nenhuma o diz,
 *  e não vão para lado nenhum. Decisão do Diogo a 26/12/2026; nenhum jurista leu ainda o texto. */
export const CARRO_NA_IA_DESDE: string | null = "2026-12-27";

/** Quem aceitou `termos` leu que os números do carro vão para a IA? Sem versão, ou com uma antiga, não. */
export const carroPodeIr = (termos: string | null | undefined, desde: string | null = CARRO_NA_IA_DESDE): boolean =>
  desde !== null && !!termos && termos >= desde;

/** O campo escondido dos formulários em que se aceita, com a versão que a página mostrou. */
export const CAMPO_VERSAO = "versao_legal";

/** Quem aceitou viu mesmo a versão atual? Numa página aberta antes de o texto mudar, não: o campo
 *  traz a versão anterior, ou falta (nas páginas de antes de ele existir). */
export function viuVersaoAtual(dados: FormData): boolean {
  return dados.get(CAMPO_VERSAO) === VERSAO_LEGAL;
}

/** Troca os campos {X} pelos dados da empresa, ou pelo marcador visível se faltarem. */
export function preencher(texto: string, dados: DadosEmpresa, marcadores: Record<CampoEmpresa, string>): string {
  return texto.replace(/\{(EMPRESA|NIF|MORADA|TELEFONE|EMAIL_PRIVACIDADE|EMAIL|RAL)\}/g, (_, k: CampoEmpresa) => {
    const v = dados[k]?.trim();
    return v ? v : marcadores[k];
  });
}

/** Campos que ainda faltam (para o aviso no topo e para o Super Admin). */
export function camposEmFalta(dados: DadosEmpresa): CampoEmpresa[] {
  return CAMPOS_EMPRESA.filter((k) => !dados[k]?.trim());
}
