import "server-only";
import type { SupabaseClient } from "@supabase/supabase-js";
import { compararCurvas, tracos, trocosDasMedidas, trocosDetetados, type CurvaDuelo } from "./duelo";
import { escolherMapa, numerosOficiais, type Mapa } from "./mapa";
import { lerVolta, MAX_FICHEIRO } from "./volta-ficheiro";

/** Um duelo possível, como o devolve `duelo_opcoes` (ids de voltas e o nome público). */
export type OpcaoDuelo = {
  jogo: string; pista: string; carro: string; condicao: string; colega: string;
  minha_volta: string; meu_ms: number; volta_colega: string; colega_ms: number;
};

export type Duelo = {
  opcao: OpcaoDuelo;
  curvas: CurvaDuelo[];
  pontos: { d: number; eu: number; colega: number }[];
  comprimentoM: number;
  /** Troços com a numeração da minha sessão (a do mapa); senão encontrados na volta. */
  numeracaoDaSessao: boolean;
  /** Essa numeração é a oficial da pista (o mapa traz todas as curvas, mesmo sem medidas). */
  oficiais: boolean;
  mapa: { mapa: Mapa; volta: number } | null;
};

type Volta = { id: string; session_id: string; ficheiro_storage: string | null };

/** Descarrega e lê o ficheiro de uma volta com a sessão de quem pede (a RLS do Storage só
 *  deixa ler as próprias e as dos colegas feitas em equipa). */
export async function lerFicheiro(supabase: SupabaseClient, caminho: string | null) {
  if (!caminho?.startsWith("laps/")) return null;
  const { data, error } = await supabase.storage.from("laps").download(caminho.slice("laps/".length));
  if (error || !data || data.size > MAX_FICHEIRO) return null;
  return lerVolta(new Uint8Array(await data.arrayBuffer()));
}

/** A sessão destas voltas (todas da mesma) tem os números oficiais das curvas? */
export function oficiaisDaSessao(voltas: unknown[] | null): boolean {
  const s = (voltas?.[0] as { sessions?: { jogo?: unknown; condicoes?: unknown } } | undefined)?.sessions;
  return numerosOficiais(s?.jogo, s?.condicoes);
}

/** O duelo escolhido: só um par que a função devolveu (nunca ids vindos só do endereço).
 *  `null` se alguma leitura falhar ou se uma das voltas não tiver telemetria legível. */
export async function carregarDuelo(supabase: SupabaseClient, opcao: OpcaoDuelo): Promise<Duelo | null> {
  const { data: linhas, error } = await supabase
    .from("laps")
    .select("id, session_id, ficheiro_storage")
    .in("id", [opcao.minha_volta, opcao.volta_colega]);
  if (error || !linhas) return null;
  const minha = (linhas as Volta[]).find((l) => l.id === opcao.minha_volta);
  const dela = (linhas as Volta[]).find((l) => l.id === opcao.volta_colega);
  if (!minha || !dela) return null;
  const [eu, colega, medidas, sessao] = await Promise.all([
    lerFicheiro(supabase, minha.ficheiro_storage),
    lerFicheiro(supabase, dela.ficheiro_storage),
    supabase.from("corner_metrics").select("curva, travagem_m, aceleracao_m").eq("lap_id", minha.id),
    supabase.from("laps").select("numero, valida, tempo_ms, mapa, sessions!inner(jogo, condicoes)").eq("session_id", minha.session_id).not("mapa", "is", null),
  ]);
  if (!eu || !colega || eu.amostras.length < 2 || colega.amostras.length < 2) return null;
  const comprimentoM = Math.min(eu.comprimentoM, colega.comprimentoM);
  const doMapa = medidas.error ? [] : trocosDasMedidas((medidas.data ?? []) as never[], comprimentoM);
  const numeracaoDaSessao = doMapa.length > 0;
  const trocos = numeracaoDaSessao ? doMapa : trocosDetetados(eu.amostras, comprimentoM);
  return {
    opcao,
    curvas: compararCurvas(eu.amostras, colega.amostras, trocos),
    pontos: tracos(eu.amostras, colega.amostras, comprimentoM),
    comprimentoM,
    numeracaoDaSessao,
    oficiais: numeracaoDaSessao && oficiaisDaSessao(sessao.data),
    // O mapa só com a numeração da sessão (senão os números não batiam certo).
    mapa: numeracaoDaSessao && !sessao.error ? escolherMapa(sessao.data ?? []) : null,
  };
}
