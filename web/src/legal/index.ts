import type { Locale } from "@/i18n/config";
import { br } from "./br";
import { en } from "./en";
import { es } from "./es";
import { pt } from "./pt";
import type { TextosLegais } from "./tipos";

export const TEXTOS_LEGAIS: Record<Locale, TextosLegais> = { pt, br, es, en };
export type DocLegal = "termos" | "privacidade" | "cookies";
