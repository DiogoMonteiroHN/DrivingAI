import "server-only";
import type { Contexto } from "./avancado-dados";
import { tipoDaSessao } from "./biblioteca";
import { nomeDaEquipa } from "./equipas-f1";
import type { CarroQuadro, RespostaExtras } from "./extras-ecra";
import { descomprimirExtras, MAX_FICHEIRO_EXTRAS } from "./extras-ficheiro";
import { lerExtrasDescomprimidos, saoDaVolta, type ExtrasFicheiro } from "./extras-formato";
import { lerRival } from "./extras-rival";
import type { ClienteConfirmado } from "./supabase-cliente";

// Extras da volta (docs/formatos/EXTRAS-DA-VOLTA.md): as leituras do modo avançado. Tudo com a sessão
// do piloto (RLS), nunca com service_role. Um servidor sem a migração (tabela, bucket ou função em
// falta) responde erro, e aqui um erro é o mesmo que não haver: a página fica como sem extras.

/** Guardam-se e mostram-se dados dos outros carros? Só com um "sim" do servidor (Super Admin). */
export async function concorrentesLigados(supabase: ClienteConfirmado): Promise<boolean> {
  const { data, error } = await supabase.rpc("extras_concorrentes");
  return !error && data === true;
}

const BUCKET = "telemetria";
type DaSessao = Pick<Contexto, "supabase" | "userId"> & { sessao: { id: string } };
const pasta = (c: DaSessao) => `${c.userId}/${c.sessao.id}`;

/** Os números das voltas desta sessão com ficheiro de extras. */
async function comFicheiro(c: Contexto): Promise<number[]> {
  const { data } = await c.supabase.storage.from(BUCKET).list(pasta(c), { limit: 1000 });
  const existe = new Set(c.voltas.map((v) => v.numero));
  return (data ?? []).flatMap(({ name }) => {
    const n = /^(\d{1,3})\.zst$/.exec(name)?.[1];
    return n !== undefined && existe.has(Number(n)) ? [Number(n)] : [];
  }).sort((a, b) => a - b);
}

/** Que separadores há nesta sessão, sem trazer nada do que lá vai. */
export async function haExtras(c: Contexto): Promise<{ carro: boolean; concorrentes: boolean }> {
  const [linhas, ficheiros, quadro, ligado] = await Promise.all([
    c.supabase.from("lap_extras").select("numero").eq("session_id", c.sessao.id).limit(1),
    comFicheiro(c),
    c.supabase.from("sessao_concorrentes").select("session_id").eq("session_id", c.sessao.id).limit(1),
    concorrentesLigados(c.supabase),
  ]);
  return { carro: !!linhas.data?.length || ficheiros.length > 0, concorrentes: ligado && !!quadro.data?.length };
}

async function lerQuadro(c: Contexto): Promise<{ carros: CarroQuadro[]; final: boolean } | null> {
  const { data } = await c.supabase.from("sessao_concorrentes").select("dados").eq("session_id", c.sessao.id).maybeSingle();
  const dados = data?.dados as { final: boolean; carros: CarroQuadro[] } | undefined;
  // Só as chaves que o ecrã usa: o piloto e o número de um carro da IA ficam no servidor.
  return dados ? {
    final: dados.final,
    carros: dados.carros.map(({ carro, ia, eu, equipa, grelha, pos, estado, paragens, pen_s, avisos, voltas }) =>
      ({ carro, ia, eu, equipa, grelha, pos, estado, paragens, pen_s, avisos, voltas })),
  } : null;
}

/** Tudo menos os ficheiros das voltas, que se pedem um a um. `null`: não foi possível ler. */
export async function carregarExtras(c: Contexto): Promise<RespostaExtras | null> {
  const [linhas, ficheiros, quadro] = await Promise.all([
    c.supabase.from("lap_extras").select("numero, carro").eq("session_id", c.sessao.id).order("numero"),
    comFicheiro(c),
    concorrentesLigados(c.supabase).then((sim) => (sim ? lerQuadro(c) : null)),
  ]);
  if (linhas.error) return null;
  const { carro, concorrentes } = c.d.conta.avancado;
  const equipas = Object.fromEntries((quadro?.carros ?? []).flatMap(({ equipa }) => {
    const nome = nomeDaEquipa(equipa);
    return nome ? [[String(equipa), nome]] : [];
  }));
  return {
    textos: { carro, concorrentes }, compostos: c.d.conta.estilo.compostos as Record<string, string>, equipas,
    linhas: linhas.data as RespostaExtras["linhas"], ficheiros,
    quadro: quadro && { ...quadro, corrida: tipoDaSessao(c.sessao.tipo_sessao) === "corrida" },
  };
}

/** O ficheiro de uma volta, já descomprimido e conferido: do tamanho certo, bem formado e desta volta
 *  (um que tenha ficado de uma volta desfeita não serve). */
export async function ficheiroDeExtras(
  c: DaSessao, v: { numero: number; tempo_ms: number | null },
): Promise<{ raw: Uint8Array; extras: ExtrasFicheiro } | null> {
  const { data, error } = await c.supabase.storage.from(BUCKET).download(`${pasta(c)}/${v.numero}.zst`);
  if (error || !data || data.size > MAX_FICHEIRO_EXTRAS) return null;
  const raw = descomprimirExtras(new Uint8Array(await data.arrayBuffer()));
  const extras = raw && lerExtrasDescomprimidos(raw);
  return raw && extras && saoDaVolta(extras, v) ? { raw, extras } : null;
}

/** Um rival com o traçado guardado na volta escolhida, com o nome que o site lhe dá. `null`: não há
 *  (ou os concorrentes estão desligados: não se distingue). */
export async function rivalDaVolta(c: Contexto, v: { numero: number; tempo_ms: number | null }, id: string) {
  const alvo = lerRival(id);
  if (!alvo || !(await concorrentesLigados(c.supabase))) return null;
  const [f, quadro] = await Promise.all([ficheiroDeExtras(c, v), lerQuadro(c)]);
  const rival = f?.extras.rivais.find((r) => r.carro === alvo.carro && r.volta === alvo.volta);
  if (!f || !rival) return null;
  const { nomes } = c.d.conta.avancado;
  const carro = quadro?.carros.find((x) => x.carro === alvo.carro);
  const equipa = nomeDaEquipa(carro?.equipa);
  const da = (k: "s1" | "s2" | "s3" | "comp") => carro?.voltas?.[k]?.[alvo.volta - 1] ?? null;
  const n = String(alvo.carro + 1);
  return {
    rival, passoM: f.extras.passoRapidoM, comprimentoM: f.extras.comprimentoM, composto: da("comp"),
    setores: da("s1") || da("s2") || da("s3") ? [da("s1"), da("s2"), da("s3")] : null,
    nome: `${nomes.r.replace("{n}", n)}${equipa ? ` · ${equipa}` : ""}`, naFrase: nomes.naFrase.r.replace("{n}", n),
  };
}
