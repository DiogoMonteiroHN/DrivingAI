import "server-only";
import type { SupabaseClient } from "@supabase/supabase-js";
import { trocosDasMedidas, trocosDetetados } from "./duelo";
import { lerFicheiro } from "./duelo-dados";
import { alvos, consistencia, medirEstilo, perfilEstilo, type Alvo, type Estilo, type MedidaEstilo, type SessaoAlvo } from "./estilo";

/** Sessões lidas (as mais recentes) e voltas descarregadas no máximo (uma por sessão). */
export const MAX_SESSOES_ESTILO = 50;
export const MAX_VOLTAS_ESTILO = 6;

type VoltaE = SessaoAlvo["laps"][number] & { id: string; ficheiro_storage: string | null };
type Sessao = Omit<SessaoAlvo, "laps"> & { id: string; created_at: string; laps: VoltaE[] };

export type DadosEstilo = {
  estilo: Estilo; voltasEscolhidas: number; voltasLidas: number; jogo: string | null; alvos: Alvo[]; nivel: string | null;
};

/** O meu estilo (só as minhas voltas: a RLS e o filtro por user_id) e a volta-alvo. */
export async function carregarEstilo(supabase: SupabaseClient, userId: string): Promise<DadosEstilo | null> {
  const [{ data, error }, lic] = await Promise.all([
    supabase
      .from("sessions")
      .select("id, created_at, jogo, pista, carro, condicoes, laps(id, tempo_ms, valida, microsetores_ms, ficheiro_storage)")
      .eq("user_id", userId)
      .order("created_at", { ascending: false })
      .limit(MAX_SESSOES_ESTILO),
    supabase.from("licenses").select("nivel").eq("user_id", userId).maybeSingle(),
  ]);
  if (error || !data) return null;
  const sessoes = data as unknown as Sessao[];
  // Sem licença lida: null (o alvo usa a parte do primeiro nível, mas a página não diz um nível).
  const nivel = lic.error ? null : ((lic.data?.nivel as string | undefined) ?? null);
  // A melhor volta com telemetria de cada uma das sessões mais recentes.
  // Só o jogo da sessão mais recente: o volante e as curvas não se comparam entre jogos.
  const jogo = sessoes[0]?.jogo ?? null;
  const escolhidas = sessoes
    .filter((s) => s.jogo === jogo)
    .map((s) => s.laps
      .filter((l) => l.valida && l.tempo_ms && l.tempo_ms > 0 && l.ficheiro_storage)
      .sort((a, b) => (a.tempo_ms as number) - (b.tempo_ms as number))[0])
    .filter((l): l is VoltaE => !!l)
    .slice(0, MAX_VOLTAS_ESTILO);
  const medidas: MedidaEstilo[] = [];
  let voltasLidas = 0;
  await Promise.all(escolhidas.map(async (l) => {
    // Uma volta que falha não deita a página abaixo: só não conta.
    const [v, cm] = await Promise.all([
      lerFicheiro(supabase, l.ficheiro_storage).catch(() => null),
      supabase.from("corner_metrics").select("curva, travagem_m, aceleracao_m").eq("lap_id", l.id),
    ]);
    if (!v || v.amostras.length < 3) return;
    voltasLidas++;
    const doMapa = cm.error ? [] : trocosDasMedidas((cm.data ?? []) as never[], v.comprimentoM);
    const trocos = doMapa.length ? doMapa : trocosDetetados(v.amostras, v.comprimentoM);
    for (const t of trocos) {
      const m = medirEstilo(v.amostras, t);
      if (m) medidas.push(m);
    }
  }));
  // Consistência: a sessão mais recente com 3 ou mais voltas que contam.
  const comVoltas = sessoes
    .map((s) => s.laps.filter((l) => l.valida && l.tempo_ms && l.tempo_ms > 0).map((l) => l.tempo_ms as number))
    .find((t) => consistencia(t).desvioMs !== null) ?? [];
  if (escolhidas.length > 0 && voltasLidas === 0) console.error("estilo: não foi possível ler nenhuma volta");
  return {
    estilo: perfilEstilo(medidas, comVoltas), voltasEscolhidas: escolhidas.length, voltasLidas, jogo,
    alvos: alvos(sessoes, nivel), nivel,
  };
}
