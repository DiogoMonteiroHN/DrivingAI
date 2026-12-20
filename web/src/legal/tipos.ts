/** Páginas legais (passo 4.6): Termos, Privacidade e Cookies, nas 4 línguas.
 *  Os campos {EMPRESA}, {NIF}, {MORADA}, {EMAIL}, {EMAIL_PRIVACIDADE} e {RAL} vêm dos dados
 *  da empresa (Super Admin); enquanto faltarem, aparece um marcador visível ([NOME DA
 *  EMPRESA], …). Rascunho por rever por um jurista: a página diz isso em destaque. */

/** Um parágrafo, ou uma lista (array de itens). */
export type Bloco = string | string[];
export type Secao = { t: string; p: Bloco[] };
export type Documento = { titulo: string; resumo: string; secoes: Secao[] };
export type TextosLegais = {
  termos: Documento;
  privacidade: Documento;
  cookies: Documento;
  /** Aviso de rascunho, no topo de cada página. */
  rascunho: string;
  versao: string;
  /** Marcadores para os campos ainda por preencher. */
  marcadores: Record<CampoEmpresa, string>;
  /** Ligações entre as páginas e no rodapé. */
  nav: { termos: string; privacidade: string; cookies: string; rotulo: string };
};

export const CAMPOS_EMPRESA = ["EMPRESA", "NIF", "MORADA", "EMAIL", "EMAIL_PRIVACIDADE", "RAL"] as const;
export type CampoEmpresa = (typeof CAMPOS_EMPRESA)[number];
export type DadosEmpresa = Partial<Record<CampoEmpresa, string>>;

/** Versão dos textos (data). Muda quando os Termos ou a Privacidade mudam de forma importante;
 *  é a que fica guardada na conta de quem aceita. */
export const VERSAO_LEGAL = "2026-12-20";

/** Troca os campos {X} pelos dados da empresa, ou pelo marcador visível se faltarem. */
export function preencher(texto: string, dados: DadosEmpresa, marcadores: Record<CampoEmpresa, string>): string {
  return texto.replace(/\{(EMPRESA|NIF|MORADA|EMAIL_PRIVACIDADE|EMAIL|RAL)\}/g, (_, k: CampoEmpresa) => {
    const v = dados[k]?.trim();
    return v ? v : marcadores[k];
  });
}

/** Campos que ainda faltam (para o aviso no topo e para o Super Admin). */
export function camposEmFalta(dados: DadosEmpresa): CampoEmpresa[] {
  return CAMPOS_EMPRESA.filter((k) => !dados[k]?.trim());
}
