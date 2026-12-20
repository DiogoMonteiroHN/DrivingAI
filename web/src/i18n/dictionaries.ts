import "server-only";
import type { Locale } from "./config";

// Todo o texto do site vem daqui (nenhum texto escrito nos componentes).
const dictionaries = {
  pt: () => import("./dictionaries/pt.json").then((m) => m.default),
  br: () => import("./dictionaries/br.json").then((m) => m.default),
  es: () => import("./dictionaries/es.json").then((m) => m.default),
  en: () => import("./dictionaries/en.json").then((m) => m.default),
};

export type Dictionary = Awaited<ReturnType<(typeof dictionaries)["pt"]>>;
export const getDictionary = (l: Locale): Promise<Dictionary> => dictionaries[l]();
