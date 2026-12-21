import type { Locale } from "@/i18n/config";
import { br } from "./br";
import { en } from "./en";
import { es } from "./es";
import { pt } from "./pt";
import type { TextosLegais } from "./tipos";

// Páginas legais de cada língua do registo (`i18n/linguas.ts`). Ficam importadas uma a uma de
// propósito: uma língua no registo sem termos, privacidade e cookies não compila (o tipo exige
// uma entrada por língua), e o teste `src/lib/linguas.test.ts` confirma que o ficheiro existe.
export const TEXTOS_LEGAIS: Record<Locale, TextosLegais> = { pt, br, es, en };
export type DocLegal = "termos" | "privacidade" | "cookies";
