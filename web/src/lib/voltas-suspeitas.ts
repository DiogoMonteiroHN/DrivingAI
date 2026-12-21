/** Motivos de suspeita de uma volta (4.5), os mesmos códigos de
 *  `public.motivos_volta_suspeita` (migração 20261220040000). Só para o Super Admin
 *  (ferramenta interna: só em português). Os limites são uma proposta, a afinar com voltas
 *  reais: estão explicados na migração. */
export const MOTIVOS: Readonly<Record<string, string>> = {
  setores: "setores não somam o tempo (> 10 ms)",
  velocidade: "velocidade média acima de 300 km/h nesta pista",
  sem_ficheiro: "sem o ficheiro da telemetria no Storage",
  ficheiro_tamanho: "ficheiro da telemetria com tamanho impossível",
  abaixo_minimo: "abaixo do tempo mínimo",
};

/** Lista legível dos motivos; códigos desconhecidos (ou valores que não são texto) aparecem
 *  como "motivo desconhecido", nunca o valor tal e qual. */
export function rotuloMotivos(motivos: unknown): string {
  if (!Array.isArray(motivos) || motivos.length === 0) return "";
  return motivos
    .map((m) => (typeof m === "string" && Object.hasOwn(MOTIVOS, m) ? MOTIVOS[m] : "motivo desconhecido"))
    .join("; ");
}
