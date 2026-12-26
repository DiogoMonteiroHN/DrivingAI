import type { SupabaseClient } from "@supabase/supabase-js";
import { eCorrida, factosEquipa, fraseFacto, type VoltaFactos } from "@/lib/equipa-factos";
import { lerLeiturasEquipa } from "@/lib/equipa-factos-dados";
import { ESPECIALISTAS, type IdEspecialista } from "@/lib/equipa-sessao";
import { podemChegar } from "@/lib/extras-ecra";
import { frasesVoz } from "@/lib/frases-voz";
import { prioridades } from "@/lib/prioridades";
import type { Sep } from "@/lib/tempos";
import { Cartao } from "../../../_painel/blocos";
import { TRACO } from "../../../_painel/icones";
import { ICONE_ESPECIALISTA } from "./icones-equipa";

type T = {
  titulo: string; texto: string; semNada: string; semDados: string; nota: string; prioridades: string; semTempo: string;
  factos: Record<string, string>; compostos: Record<string, string>; nomes: Record<string, string>;
};

/** Os que deixam de estar "sem dados" quando chegam os extras da volta (ver equipa-factos). */
const DO_CARRO = new Set<IdEspecialista>(["pneus", "energia", "estratega", "sistemas"]);

/** Estes só a conversa os diz: aqui eram só mais números. */
const SO_NA_CONVERSA = new Set<string>(["bateria_meta", "bateria_volta"]);

/** "A tua equipa" (passo 3.5): o que cada especialista mediu na sessão, com o número de voltas
 *  que o sustenta (os mesmos factos que o engenheiro recebe no debrief). Quem não tem nada a
 *  assinalar e quem não tem dados ficam cada um na sua linha. Sem nada para mostrar: sem cartão. */
export async function EquipaSessao({ supabase, userId, sessao, voltas, codigo, sep, t, aChegar, compostos, campos }: {
  supabase: SupabaseClient; userId: string;
  sessao: { id: string; created_at: string; jogo: string; tipo_sessao: string; condicoes: unknown };
  voltas: VoltaFactos[]; codigo: string; sep: Sep; t: T;
  /** O que dizer quando os dados do carro podem ainda vir a caminho. */
  aChegar: string;
  compostos: Record<string, string>; campos: Record<string, string>;
}) {
  const [leituras, frases] = await Promise.all([lerLeiturasEquipa(supabase, userId, sessao.id), frasesVoz(codigo)]);
  const { factos, semNada, semDados } = factosEquipa({
    jogo: sessao.jogo, tipo_sessao: sessao.tipo_sessao, condicoes: sessao.condicoes, voltas, frases, ...leituras,
  });
  if (factos.length === 0 && semNada.length === 0) return null;
  const textos = { factos: t.factos, compostos: { ...compostos, ...t.compostos }, campos, lingua: codigo };
  const primeiro = prioridades(factos, { voltas: voltas.length, corrida: eCorrida(sessao) });
  const lista = new Intl.ListFormat(codigo, { type: "conjunction" });
  const nomes = (ids: IdEspecialista[]) => lista.format(ids.map((id) => t.nomes[id] ?? id));
  return (
    <Cartao titulo={t.titulo} idTitulo="equipa-titulo">
      <p className="max-w-prose text-texto-2">{t.texto}</p>
      {primeiro.length > 0 && (
        <section aria-labelledby="equipa-prioridades" className="space-y-2">
          <h3 id="equipa-prioridades" className="font-semibold">{t.prioridades}</h3>
          {/* Sem números: o debrief, que também lê as retas, pode dar outra ordem. */}
          <ul className="max-w-prose list-disc space-y-1 pl-5 tabular-nums">
            {primeiro.map(({ facto, ms }) => (
              <li key={facto.chave}>{fraseFacto(facto, textos, sep)}{ms === null && <span className="text-texto-2"> {t.semTempo}</span>}</li>
            ))}
          </ul>
        </section>
      )}
      <ul className="grid gap-x-8 sm:grid-cols-2">
        {ESPECIALISTAS.map((id) => {
          const meus = factos.filter((f) => f.especialista === id && !SO_NA_CONVERSA.has(f.chave));
          if (meus.length === 0) return null;
          const Icone = ICONE_ESPECIALISTA[id];
          return (
            <li key={id} className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 border-b border-linha py-3">
              <Icone aria-hidden size={20} strokeWidth={TRACO} className="mt-0.5 text-texto-3" />
              <div>
                <p className="font-semibold">{t.nomes[id] ?? id}</p>
                <p className="text-texto-2 tabular-nums">{meus.map((f) => fraseFacto(f, textos, sep)).join(" ")}</p>
              </div>
            </li>
          );
        })}
      </ul>
      {semNada.length > 0 && <p className="text-texto-2">{t.semNada.replace("{lista}", nomes(semNada))}</p>}
      {semDados.length > 0 && <p className="text-texto-2">{t.semDados.replace("{lista}", nomes(semDados))}</p>}
      {leituras.extras === false && semDados.some((id) => DO_CARRO.has(id)) && podemChegar(sessao) && <p className="text-texto-2">{aChegar}</p>}
      <p className="text-sm text-texto-3">{t.nota}</p>
    </Cartao>
  );
}
