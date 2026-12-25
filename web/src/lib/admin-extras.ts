/** Super Admin → Extras da volta: o espaço que os extras de todos os pilotos já ocupam (a função
 *  `admin_extras` da base de dados) e quando se avisa. Funções puras, com testes. */
export type EspacoExtras = { bytes: number; teto: number; ficheiros: number; quadros: number; concorrentes: boolean };

/** A partir daqui aparece o aviso em todo o Super Admin: 210 dos 300 MB. Cheio, a app deixa de enviar
 *  extras novos (as voltas normais continuam). */
export const AVISO_PCT = 70;

/** Quanto está ocupado, em percentagem inteira para baixo (não se diz 70 % antes de lá chegar). */
export const ocupado = (e: Pick<EspacoExtras, "bytes" | "teto">): number => (e.teto > 0 ? Math.floor((Number(e.bytes) / Number(e.teto)) * 100) : 0);

/** Bytes em MB de 1024 × 1024, como está escrito o limite. */
export function megas(bytes: number, lang: string): string {
  const mb = Number(bytes) / 1024 / 1024;
  return `${new Intl.NumberFormat(lang, { maximumFractionDigits: mb < 10 ? 1 : 0 }).format(mb)} MB`;
}
