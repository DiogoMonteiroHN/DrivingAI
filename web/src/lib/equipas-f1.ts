/** Nome da equipa de cada carro no F1 25, pelo `m_teamId` que o jogo publica. Tabela da EA: «Data
 *  Output from F1 25: 2026 Season Pack», apêndice das equipas. Um id que não está aqui fica sem
 *  nome (o carro é só "Carro 7"): nunca se adivinha.
 *
 *  Só o nome, em texto, para o piloto saber que carro é: sem logótipos nem cores das equipas
 *  (docs/legal/marcas-e-licencas.md). */
const F2 = ["Art GP", "Campos", "Rodin Motorsport", "AIX Racing", "DAMS", "Hitech", "MP Motorsport", "Prema", "Trident", "Van Amersfoort Racing", "Invicta"];
const F1 = ["Mercedes", "Ferrari", "Red Bull Racing", "Williams", "Aston Martin", "Alpine", "RB", "Haas", "McLaren"];

const seguidas = (de: number, nomes: string[]): [number, string][] => nomes.map((n, i) => [de + i, n]);
const EQUIPAS: ReadonlyMap<number, string> = new Map([
  ...seguidas(0, [...F1, "Sauber"]),
  ...seguidas(158, F2), // F2 de 2024
  ...seguidas(185, [...F1, "Sauber"]), // F1 de 2024
  ...seguidas(465, F2), // F2 de 2025
  ...seguidas(476, [...F1, "Audi", "Cadillac"]), // F1 de 2026
  ...seguidas(489, F2), // F2 de 2026
]);

export const nomeDaEquipa = (id: number | null | undefined): string | null => (id == null ? null : EQUIPAS.get(id) ?? null);
