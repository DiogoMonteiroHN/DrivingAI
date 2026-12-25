/** A montagem do que o engenheiro sabe de uma sessão, num só sítio: usam-na o debrief escrito e a
 *  conversa por voz (lib/chamada-valores). Todas as leituras são com a sessão do piloto (RLS). O
 *  que vem de módulos só do servidor (programas, dicionário, frases) entra por `dep`: assim este
 *  ficheiro corre nos testes (node --test). */
import { lerAnuladas } from "./anulada-dados.ts";
import { contextoSessao, type DecisaoAnterior, type SessaoDebrief, type VoltaDebrief } from "./debrief.ts";
import { type FactosEquipa, factosEquipa, factosParaModelo, type LeiturasEquipa } from "./equipa-factos.ts";
import { lerLeiturasEquipa } from "./equipa-factos-dados.ts";
import { podemChegar } from "./extras-ecra.ts";
import { grelhaMicrosetores } from "./microsetores.ts";
import { rotuloPista } from "./pistas.ts";
import type { ClienteConfirmado } from "./supabase-cliente.ts";

/** A sessão para o debrief, se for deste piloto; null se não existir, for de outro ou falhar. */
export async function lerSessaoDebrief(supabase: ClienteConfirmado, userId: string, sessao: string): Promise<SessaoDebrief | null> {
  const { data, error } = await supabase
    .from("sessions")
    .select("jogo, pista, carro, tipo_sessao, condicoes, created_at, laps(numero, tempo_ms, valida, s1_ms, s2_ms, s3_ms, microsetores_ms, mapa, corner_metrics(curva, travagem_m, vmin_kmh, aceleracao_m, delta_ms))")
    .eq("id", sessao)
    .eq("user_id", userId)
    .maybeSingle();
  return error || !data ? null : (data as unknown as SessaoDebrief);
}

/** O mesmo que a conversa por voz diz nas notas (chamada-valores), para o debrief escrito. */
const A_CHEGAR = "Data about the car (tyres, brakes, engine, battery, damage) may still be on its way from the driver's PC: say you do not have it yet, never that it was not measured, nor that it will come.";

export type DependenciasContexto = {
  /** Os programas de treino em texto, com os nomes na língua do piloto; "" se não se leram. */
  programas: () => Promise<string>;
  /** As frases do engenheiro (lib/frases-voz) e os nomes dos valores do setup. */
  frases: () => Promise<Record<string, string>>;
  campos: Record<string, string>;
};
export type ContextoDebrief = {
  contexto: string; equipa: FactosEquipa; pista: string;
  /** O que se leu para o montar: a conversa por voz faz daqui os valores e as notas. */
  voltas: VoltaDebrief[]; leituras: LeiturasEquipa; anteriores: DecisaoAnterior[]; programas: string;
  /** Os dados do carro (extras da volta) ainda não chegaram, mas podem vir a caminho do PC. */
  aChegar: boolean;
};

/** O contexto completo: a sessão, os factos da equipa, as decisões anteriores e os programas. */
export async function montarContexto(
  supabase: ClienteConfirmado, userId: string, sessao: string, s: SessaoDebrief, dep: DependenciasContexto,
): Promise<ContextoDebrief> {
  // Memória: decisões de debriefs anteriores na mesma pista e carro (outras sessões), e os
  // programas de treino (3.4: o engenheiro sugere-os pelo nome e sabe quais estão feitos).
  // Tudo ao mesmo tempo.
  const [anuladas, { data: anteriores }, programas, lidas, frases] = await Promise.all([
    lerAnuladas(supabase, sessao),
    supabase
      .from("debrief_decisoes")
      .select("tipo, texto, created_at, sessions!inner(jogo, pista, carro, condicoes)")
      .eq("sessions.jogo", s.jogo)
      .eq("sessions.pista", s.pista)
      .eq("sessions.carro", s.carro)
      .neq("session_id", sessao)
      .order("created_at", { ascending: false })
      .limit(10),
    dep.programas(),
    lerLeiturasEquipa(supabase, userId, sessao),
    dep.frases(),
  ]);
  // Os extras da volta vêm à parte da volta e só depois de o piloto aceitar o texto que os descreve: numa
  // sessão recente, não haver nenhum não prova que não se mediram. Fica "não se sabe", sem "sem dados".
  const aChegar = lidas.extras === false && podemChegar(s);
  const leituras = aChegar ? { ...lidas, extras: undefined } : lidas;
  const laps = s.laps.map((v) => ({ ...v, anulada_m: anuladas.get(v.numero) ?? null }));
  const pista = rotuloPista(s.pista, "track id {id} (name unknown)", "en", s.jogo);
  const equipa = factosEquipa({
    jogo: s.jogo, tipo_sessao: s.tipo_sessao, condicoes: s.condicoes, voltas: laps, frases, ...leituras,
  });
  const decisoes = ((anteriores ?? []) as unknown as (DecisaoAnterior & { sessions: { condicoes: unknown } })[])
    .map((d) => ({ tipo: d.tipo, texto: d.texto, created_at: d.created_at, condicoes: d.sessions.condicoes }));
  const partes = [
    contextoSessao({ ...s, laps }, pista, decisoes, grelhaMicrosetores(laps)),
    factosParaModelo(equipa, dep.campos),
    aChegar ? A_CHEGAR : "",
    programas,
  ];
  return {
    contexto: partes.filter((p) => p !== "").join("\n\n"), equipa, pista,
    voltas: laps, leituras, anteriores: decisoes, programas, aChegar,
  };
}
