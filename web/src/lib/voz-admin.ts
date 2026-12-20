import "server-only";
import { type CodigoLingua, REGISTO_LINGUAS } from "@/i18n/linguas";
import { supabaseServidor } from "./supabase";

/** As línguas da voz (as do registo, `i18n/linguas.ts`) e a frase de comparação de cada uma
 *  (a mesma que a Conta B grava em web/public/vozes/amostras/<língua>.ogg, a partir da
 *  biblioteca), para ouvir as duas vozes lado a lado no Super Admin. */
export const LINGUAS_VOZ: readonly CodigoLingua[] = REGISTO_LINGUAS.map((l) => l.codigo);
export type LinguaVoz = CodigoLingua;
export const FRASE_AMOSTRA: Record<LinguaVoz, string> = {
  "pt-PT": "Curva 3: estás a travar na placa dos 100. Trava nos 50.",
  "pt-BR": "Curva 3: você está freando na placa de 100. Freia na placa de 50.",
  "es-ES": "Curva 3: estás frenando en el cartel de 100. Frena en el de 50.",
  "en-GB": "Turn 3: you're braking at the 100 board. Brake at the 50.",
};

export type VozInfo = { id: string; nome: string; etiquetas: string };

/** Chama a função voz-admin com a sessão do Super Admin (o servidor volta a confirmar que é
 *  ele, com o 2FA). null se não der. */
export async function pedirVozAdmin(corpo: object): Promise<Response | null> {
  const url = process.env.SUPABASE_URL;
  const anon = process.env.SUPABASE_ANON_KEY;
  const supabase = await supabaseServidor();
  if (!url || !anon || !supabase) return null;
  const { data } = await supabase.auth.getSession();
  const token = data.session?.access_token;
  if (!token) return null;
  try {
    return await fetch(`${url}/functions/v1/voz-admin`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}`, apikey: anon, "Content-Type": "application/json" },
      body: JSON.stringify(corpo),
      signal: AbortSignal.timeout(25_000),
      cache: "no-store",
    });
  } catch {
    return null;
  }
}

export async function listarVozes(): Promise<VozInfo[] | null> {
  const r = await pedirVozAdmin({ acao: "vozes" });
  if (!r || !r.ok) return null;
  const j = (await r.json().catch(() => null)) as { vozes?: VozInfo[] } | null;
  return Array.isArray(j?.vozes) ? j.vozes : null;
}
