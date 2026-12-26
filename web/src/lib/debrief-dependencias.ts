import "server-only";
import { FUSO, HTML_LANG, type Locale } from "@/i18n/config";
import { getDictionary } from "@/i18n/dictionaries";
import type { DependenciasContexto, MemoriaRetas } from "./debrief-contexto";
import { ficheiroDeExtras } from "./extras-dados";
import { frasesVoz } from "./frases-voz";
import { grelhaMicrosetores } from "./microsetores";
import { estadoProgramas, programasParaEngenheiro } from "./programas";
import { programasDaBase, sessoesParaProgramas } from "./programas-dados";
import type { ClienteConfirmado } from "./supabase-cliente";

/** Uma por processo: cada mensagem do debrief escrito volta a montar o contexto. */
const memoria: MemoriaRetas = new Map();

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
    extras: async (sessao, volta) => (await ficheiroDeExtras({ supabase, userId, sessao: { id: sessao } }, volta))?.extras ?? null,
    memoria,
  };
}
