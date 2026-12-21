import "server-only";

// As frases do engenheiro por língua (id do pedaço → texto), para "A tua equipa". Ficheiros
// gerados por scripts/voz/frases_web.py; cada um só se carrega quando é preciso.
const CARREGAR: Record<string, () => Promise<{ default: Record<string, string> }>> = {
  "pt-PT": () => import("./frases-voz/pt-PT.json"),
  "pt-BR": () => import("./frases-voz/pt-BR.json"),
  "es-ES": () => import("./frases-voz/es-ES.json"),
  "en-GB": () => import("./frases-voz/en-GB.json"),
};

/** As frases na língua do site; língua sem catálogo de voz: as de pt-PT (a língua do projeto). */
export async function frasesVoz(codigo: string): Promise<Record<string, string>> {
  return (await (CARREGAR[codigo] ?? CARREGAR["pt-PT"])()).default;
}
