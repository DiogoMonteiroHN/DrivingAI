import "server-only";
import { FUSO, HTML_LANG, type Locale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import type { DependenciasContexto } from "./debrief-contexto";
import { frasesVoz } from "./frases-voz";
import { grelhaMicrosetores } from "./microsetores";
import { estadoProgramas, programasParaEngenheiro } from "./programas";
import { programasDaBase, sessoesParaProgramas } from "./programas-dados";
import type { ClienteConfirmado } from "./supabase-cliente";

/** O que o contexto do debrief precisa dos módulos só do servidor, na língua `lang`: o mesmo para
 *  o debrief escrito e para a conversa por voz. */
export async function dependenciasContexto(supabase: ClienteConfirmado, userId: string, lang: Locale): Promise<DependenciasContexto> {
  const dic = await getDictionary(lang);
  const fmtData = new Intl.DateTimeFormat(HTML_LANG[lang], { dateStyle: "short", timeZone: FUSO[lang] });
  return {
    programas: async () => {
      const [sessoes, daBase] = await Promise.all([sessoesParaProgramas(supabase, userId), programasDaBase(supabase)]);
      return sessoes
        ? `Training programmes (names in the driver's language; suggest them by these exact names for a training decision):\n${programasParaEngenheiro(
          estadoProgramas(sessoes, grelhaMicrosetores, daBase),
          dic.conta.treino.programas,
          (iso) => fmtData.format(new Date(iso)),
        )}`
        : "";
    },
    frases: () => frasesVoz(HTML_LANG[lang]),
    campos: dic.biblioteca.nomesValores,
  };
}
