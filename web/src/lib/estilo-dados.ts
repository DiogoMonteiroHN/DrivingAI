import "server-only";
import type { SupabaseClient } from "@supabase/supabase-js";
import { type CategoriaCerta, categoriaCertaPor, categoriaConfirmada } from "./carros";
import { trocosDasMedidas, trocosDetetados } from "./duelo";
import { lerFicheiro } from "./duelo-dados";
import {
  alvos, lerParecidos, medirEstilo, perfilEstilo, pneusEstilo, sessoesDoPerfil, temposConsistencia, type Alvo, type ConsumoVolta, type Estilo,
  type LinhaParecidos, type LinhaPneus,
  type MedidaEstilo, type SessaoAlvo,
} from "./estilo";

/** Sessões lidas (as mais recentes) e voltas descarregadas no máximo (uma por sessão). */
export const MAX_SESSOES_ESTILO = 50;
export const MAX_VOLTAS_ESTILO = 6;

type VoltaE = SessaoAlvo["laps"][number] & {
  id: string; ficheiro_storage: string | null; lap_consumo?: ConsumoVolta | ConsumoVolta[] | null;
};
type Sessao = Omit<SessaoAlvo, "laps"> & { id: string; created_at: string; tipo_sessao?: string; laps: VoltaE[] };

export type DadosEstilo = {
  estilo: Estilo; voltasEscolhidas: number; voltasLidas: number; jogo: string | null;
  /** O carro das voltas do perfil (null: nenhuma volta). */
  carro: string | null;
  /** Sabe-se a categoria desse carro em todas as sessões do perfil. */
  carroCerto: boolean;
  /** O mesmo para cada linha das tabelas. */
  certa: CategoriaCerta;
  alvos: Alvo[]; nivel: string | null;
  /** Pneus e combustível por pista, carro e composto (null: não foi possível ler o consumo). */
  pneus: LinhaPneus[] | null;
  /** Comparação anónima com pilotos parecidos (null: não foi possível ler). */
  parecidos: LinhaParecidos[] | null;
};

/** O meu estilo (só as minhas voltas: a RLS e o filtro por user_id) e a volta-alvo. */
export async function carregarEstilo(supabase: SupabaseClient, userId: string): Promise<DadosEstilo | null> {
  const ler = (extra: string) =>
    supabase
      .from("sessions")
      .select(`id, created_at, jogo, pista, carro, condicoes, tipo_sessao, laps(id, tempo_ms, valida, microsetores_ms, ficheiro_storage${extra})`)
      .eq("user_id", userId)
      .order("created_at", { ascending: false })
      .limit(MAX_SESSOES_ESTILO);
  const [primeira, lic, comp] = await Promise.all([
    ler(", lap_consumo(combustivel_kg, desgaste_pct, composto)"),
    supabase.from("licenses").select("nivel").eq("user_id", userId).maybeSingle(),
    // Só agregados anónimos, calculados na base de dados (nunca dados de outro piloto aqui).
    supabase.rpc("comparar_pilotos_parecidos"),
  ]);
  if (comp.error) console.error("estilo: comparação com pilotos parecidos não lida", comp.error.message);
  const parecidos = comp.error ? null : lerParecidos(comp.data);
  let { data, error } = primeira;
  // Sem a tabela do consumo (ou sem acesso): o resto do estilo continua, os pneus não.
  const comConsumo = !error;
  if (error) {
    console.error("estilo: consumo das voltas não lido", error.message);
    ({ data, error } = await ler(""));
  }
  if (error || !data) return null;
  const sessoes = data as unknown as Sessao[];
  // Sem licença lida: null (o alvo usa a parte do primeiro nível, mas a página não diz um nível).
  const nivel = lic.error ? null : ((lic.data?.nivel as string | undefined) ?? null);
  // A melhor volta com telemetria de cada uma das sessões mais recentes.
  // Só o jogo da sessão mais recente (o volante e as curvas não se comparam entre jogos) e, no
  // F1 25, só a mesma categoria (F1, F2…).
  const jogo = sessoes[0]?.jogo ?? null;
  const comVolta = sessoes
    .filter((s) => s.jogo === jogo)
    .map((s) => ({ carro: s.carro, volta: s.laps
      .filter((l) => l.valida && l.tempo_ms && l.tempo_ms > 0 && l.ficheiro_storage)
      .sort((a, b) => (a.tempo_ms as number) - (b.tempo_ms as number))[0] as VoltaE | undefined }))
    .filter((s): s is { carro: string; volta: VoltaE } => !!s.volta);
  const escolhidas = sessoesDoPerfil(jogo, comVolta).map((s) => s.volta).slice(0, MAX_VOLTAS_ESTILO);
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
  const carro = comVolta[0]?.carro ?? null;
  if (escolhidas.length > 0 && voltasLidas === 0) console.error("estilo: não foi possível ler nenhuma volta");
  const pneus = comConsumo
    ? pneusEstilo(sessoes.map((s) => ({
      created_at: s.created_at, jogo: s.jogo, pista: s.pista, carro: s.carro, tipo_sessao: s.tipo_sessao,
      laps: s.laps.flatMap((l) => {
        const c = Array.isArray(l.lap_consumo) ? l.lap_consumo[0] : l.lap_consumo;
        return c ? [c] : [];
      }),
    })))
    : null;
  return {
    estilo: perfilEstilo(medidas, temposConsistencia(jogo, carro, sessoes)), voltasEscolhidas: escolhidas.length, voltasLidas, jogo,
    carro, carroCerto: sessoes.every((s) => s.jogo !== jogo || s.carro !== carro || categoriaConfirmada(s.jogo, s.carro, s.condicoes)),
    certa: categoriaCertaPor(sessoes),
    alvos: alvos(sessoes, nivel), nivel, pneus, parecidos,
  };
}
