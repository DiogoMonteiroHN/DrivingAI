import "server-only";
import type { SupabaseClient } from "@supabase/supabase-js";
import { compararCurvas, tracos, trocosDasMedidas, trocosDetetados, type CurvaDuelo } from "./duelo";
import { lerFicheiro, oficiaisDaSessao } from "./duelo-dados";
import { escolherMapa, type Mapa } from "./mapa";
import { supabaseConfigurado } from "./supabase";
import { lerVoltaDescomprimida } from "./volta-ficheiro";

/** Uma volta aberta para estudar, como a dão `voltas_abertas` / `volta_aberta` (sem ids de
 *  conta nem de sessão: só o nome público do autor). */
export type VoltaAberta = {
  id: string; autor: string; jogo: string; pista: string; carro: string;
  condicao: string | null; tempo_ms: number; minha: boolean;
};

export type Comparacao = {
  aberta: VoltaAberta;
  /** A minha melhor volta válida na mesma pista e carro (tempo). */
  meuMs: number;
  curvas: CurvaDuelo[];
  pontos: { d: number; eu: number; colega: number }[];
  comprimentoM: number;
  numeracaoDaSessao: boolean;
  /** Essa numeração é a oficial da pista (o mapa traz todas as curvas, mesmo sem medidas). */
  oficiais: boolean;
  mapa: { mapa: Mapa; volta: number } | null;
};

const PRAZO_MS = 10_000;

/** O maior ficheiro descomprimido válido (o mesmo da função `volta-aberta`). */
const MAX_DESCOMPRIMIDO = 22 + 100_000 * 18;

/** A telemetria de uma volta aberta, pela função `volta-aberta` do Supabase (o caminho do
 *  ficheiro nunca sai do servidor; vem descomprimida e sem o número de flashbacks). null se
 *  falhar ou a volta estiver fechada. */
async function ficheiroDaVoltaAberta(supabase: SupabaseClient, volta: string) {
  const cfg = supabaseConfigurado();
  const { data } = await supabase.auth.getSession();
  const token = data.session?.access_token;
  if (!cfg || !token) return null;
  try {
    const r = await fetch(`${cfg.url}/functions/v1/volta-aberta`, {
      method: "POST",
      headers: { Authorization: `Bearer ${token}`, apikey: cfg.chave, "Content-Type": "application/json" },
      body: JSON.stringify({ volta }),
      signal: AbortSignal.timeout(PRAZO_MS),
      cache: "no-store",
    });
    if (!r.ok || Number(r.headers.get("Content-Length") ?? "0") > MAX_DESCOMPRIMIDO) return null;
    const bytes = new Uint8Array(await r.arrayBuffer());
    return bytes.length > MAX_DESCOMPRIMIDO ? null : lerVoltaDescomprimida(bytes);
  } catch {
    return null;
  }
}

type MinhaVolta = { id: string; session_id: string; tempo_ms: number; ficheiro_storage: string | null };

/** Compara uma volta aberta com a minha melhor volta válida na mesma pista e carro (do
 *  mesmo jogo), curva a curva, como o duelo da equipa. `semMinha`: não tenho volta com que
 *  comparar; `indisponivel`: falhou ler alguma das telemetrias. */
export async function carregarComparacao(
  supabase: SupabaseClient, userId: string, aberta: VoltaAberta,
): Promise<Comparacao | "semMinha" | "indisponivel"> {
  const { data, error } = await supabase
    .from("laps")
    .select("id, session_id, tempo_ms, ficheiro_storage, sessions!inner(jogo, pista, carro)")
    .eq("user_id", userId)
    // Nunca a própria volta aberta (comparar-se-ia consigo mesma).
    .neq("id", aberta.id)
    .eq("valida", true)
    .not("tempo_ms", "is", null)
    .not("ficheiro_storage", "is", null)
    .eq("sessions.jogo", aberta.jogo)
    .eq("sessions.pista", aberta.pista)
    .eq("sessions.carro", aberta.carro)
    .order("tempo_ms", { ascending: true })
    .limit(1);
  if (error) return "indisponivel";
  const minha = ((data ?? []) as unknown as MinhaVolta[])[0];
  if (!minha) return "semMinha";
  const [eu, dela, medidas, sessao] = await Promise.all([
    lerFicheiro(supabase, minha.ficheiro_storage),
    ficheiroDaVoltaAberta(supabase, aberta.id),
    supabase.from("corner_metrics").select("curva, travagem_m, aceleracao_m").eq("lap_id", minha.id),
    supabase.from("laps").select("numero, valida, tempo_ms, mapa, sessions!inner(jogo, condicoes)").eq("session_id", minha.session_id).not("mapa", "is", null),
  ]);
  if (!eu || !dela || eu.amostras.length < 2 || dela.amostras.length < 2) return "indisponivel";
  const comprimentoM = Math.min(eu.comprimentoM, dela.comprimentoM);
  const doMapa = medidas.error ? [] : trocosDasMedidas((medidas.data ?? []) as never[], comprimentoM);
  const numeracaoDaSessao = doMapa.length > 0;
  const trocos = numeracaoDaSessao ? doMapa : trocosDetetados(eu.amostras, comprimentoM);
  return {
    aberta,
    meuMs: minha.tempo_ms,
    curvas: compararCurvas(eu.amostras, dela.amostras, trocos),
    pontos: tracos(eu.amostras, dela.amostras, comprimentoM),
    comprimentoM,
    numeracaoDaSessao,
    oficiais: numeracaoDaSessao && oficiaisDaSessao(sessao.data),
    mapa: numeracaoDaSessao && !sessao.error ? escolherMapa(sessao.data ?? []) : null,
  };
}
