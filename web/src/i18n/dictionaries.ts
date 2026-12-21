import "server-only";
import type { Locale } from "./config";
import type pt from "./dictionaries/pt.json";

// Todo o texto do site vem daqui (nenhum texto escrito nos componentes). Um dicionário por
// língua do registo (`linguas.ts`), em `dictionaries/<caminho>.json`, todos com as mesmas
// chaves (confirmado pelo teste `src/lib/linguas.test.ts`). O caminho vem sempre de
// `hasLocale` (nunca do pedido sem validar).
export type Dictionary = typeof pt;
export const getDictionary = (l: Locale): Promise<Dictionary> =>
  import(`./dictionaries/${l}.json`).then((m: { default: Dictionary }) => m.default);
