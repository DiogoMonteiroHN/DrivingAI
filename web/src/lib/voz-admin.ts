import "server-only";
import { type CodigoLingua, REGISTO_LINGUAS } from "@/i18n/linguas";
import type { ClienteConfirmado } from "./supabase-cliente";

/** As línguas da voz (as do registo, `i18n/linguas.ts`) e a frase de comparação de cada uma,
 *  para ouvir as duas vozes lado a lado no Super Admin. É a que se ouve em
 *  web/public/vozes/amostras/<língua>.ogg, montada com os pedaços já gravados
 *  (`scripts/voz/montar.py --lingua <língua> --saida <ficheiro> corner.3 brake.later.15`). */
export const LINGUAS_VOZ: readonly CodigoLingua[] = REGISTO_LINGUAS.map((l) => l.codigo);
export type LinguaVoz = CodigoLingua;
export const FRASE_AMOSTRA: Record<LinguaVoz, string> = {
  "pt-PT": "Curva 3: trava 15 metros mais tarde.",
  "pt-BR": "Curva 3: freia 15 metros mais tarde.",
  "es-ES": "Curva 3: frena 15 metros más tarde.",
  "en-GB": "Turn 3: brake 15 metres later.",
};

export type VozInfo = { id: string; nome: string; etiquetas: string };

/** Chama a função voz-admin com a sessão do Super Admin (o servidor volta a confirmar que é
 *  ele, com o 2FA). null se não der. */
export async function pedirVozAdmin(supabase: ClienteConfirmado, corpo: object): Promise<Response | null> {
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  if (!url || !anon) return null;
  try {
    return await fetch(`${url}/functions/v1/voz-admin`, {
      method: "POST",
      headers: { Authorization: `Bearer ${supabase.tokenConfirmado}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify(corpo),
      signal: AbortSignal.timeout(25_000),
      cache: "no-store",
    });
  } catch {
    return null;
  }
}

export async function listarVozes(supabase: ClienteConfirmado): Promise<VozInfo[] | null> {
  const r = await pedirVozAdmin(supabase, { acao: "vozes" });
  if (!r || !r.ok) return null;
  const j = (await r.json().catch(() => null)) as { vozes?: VozInfo[] } | null;
  return Array.isArray(j?.vozes) ? j.vozes : null;
}
