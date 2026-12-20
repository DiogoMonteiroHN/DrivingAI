import "server-only";
import type { DadosEmpresa } from "@/legal/tipos";

/** Dados da empresa para as páginas legais e o rodapé. Por agora vazios: as páginas mostram
 *  marcadores visíveis ([NOME DA EMPRESA], …) até o Super Admin os preencher (4.6, parte 2). */
export async function dadosEmpresa(): Promise<DadosEmpresa> {
  return {};
}
