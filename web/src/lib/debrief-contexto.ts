/** A montagem do que o engenheiro sabe de uma sessão, num só sítio: usam-na o debrief escrito e a
 *  conversa por voz (lib/chamada-valores). Todas as leituras são com a sessão do piloto (RLS). O
 *  que vem de módulos só do servidor (programas, dicionário, frases) entra por `dep`: assim este
 *  ficheiro corre nos testes (node --test). */
import { lerAnuladas } from "./anulada-dados.ts";
import { bateriaCheia, type LinhaCarro, voltasParaRetas } from "./carro-factos.ts";
import { curvasMedidas } from "./curva-ganhar.ts";
import { contextoSessao, type DecisaoAnterior, type SessaoDebrief, type VoltaDebrief } from "./debrief.ts";
import { eCorrida, type Facto, type FactosEquipa, factosEquipa, factosParaModelo, type LeiturasEquipa, naParagem, voltasLimpas } from "./equipa-factos.ts";
import { lerLeiturasEquipa } from "./equipa-factos-dados.ts";
import { podemChegar } from "./extras-ecra.ts";
import type { ExtrasFicheiro } from "./extras-formato.ts";
import { numerosOficiais } from "./mapa.ts";
import { grelhaMicrosetores } from "./microsetores.ts";
import { rotuloPista } from "./pistas.ts";
import { notaPlano, ondeSeMuda, type Plano, planoSessao } from "./prioridades.ts";
import { factosRetas, retas } from "./retas.ts";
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
  /** O ficheiro de extras de uma volta desta sessão (o carro ao longo da pista); null se não houver ou não
   *  servir. */
  extras?: (sessao: string, volta: { numero: number; tempo_ms: number | null }) => Promise<ExtrasFicheiro | null>;
  /** O que já se calculou das retas, para não abrir os mesmos ficheiros a cada mensagem do debrief. */
  memoria?: MemoriaRetas;
};
/** Os factos das retas já calculados e até quando valem. A chave é sempre de um só piloto. */
export type MemoriaRetas = Map<string, { ate: number; factos: Facto[] }>;
export type ContextoDebrief = {
  contexto: string; equipa: FactosEquipa; pista: string;
  /** O que se leu para o montar: a conversa por voz faz daqui os valores e as notas. */
  voltas: VoltaDebrief[]; leituras: LeiturasEquipa; anteriores: DecisaoAnterior[]; programas: string;
  /** Os dados do carro (extras da volta) ainda não chegaram, mas podem vir a caminho do PC. */
  aChegar: boolean;
  /** O resumo, o que correu bem e as prioridades; null se não há nada medido de que falar. */
  plano: Plano | null;
};

/** Quanto se espera por cada ficheiro: o debrief abre sem os que faltarem. */
const PRAZO_FICHEIRO_MS = 2_000;
/** Quanto tempo se guardam as retas de uma sessão, e de quantas: o bastante para uma conversa seguida. */
const VALE_MS = 5 * 60_000;
const MAX_GUARDADAS = 200;

/** Os factos das retas, com os ficheiros das voltas que os podem dar (oito no máximo, todos ao mesmo tempo).
 *  Deles só se usam os canais do carro do piloto: os blocos dos outros carros não saem daqui.
 *  Guardam-se uns minutos em memória, por piloto e sessão. Quem chama já leu nesta mesma vez as linhas do carro
 *  com a sessão do piloto (RLS e textos aceites): sem isso não se chega aqui, nem ao que está guardado. */
async function factosDasRetas(
  { extras: ler, memoria }: DependenciasContexto & { extras: NonNullable<DependenciasContexto["extras"]> }, userId: string, sessao: string,
  s: { jogo: string; tipo_sessao: string; condicoes: unknown }, linhas: LinhaCarro[], limpas: VoltaDebrief[], prazo: number,
): Promise<Facto[]> {
  const escolhidas = new Set(voltasParaRetas(linhas, new Set(limpas.map((v) => v.numero))));
  if (escolhidas.size === 0) return [];
  const chave = JSON.stringify([userId, sessao, limpas.length, ...escolhidas]);
  const guardada = memoria?.get(chave);
  if (guardada && guardada.ate > Date.now()) return guardada.factos;
  const lidas = (await Promise.all(limpas.filter((v) => escolhidas.has(v.numero)).map(async (v) => {
    let relogio: ReturnType<typeof setTimeout> | undefined;
    const extras = await Promise.race([
      ler(sessao, v).catch(() => null), new Promise<null>((fim) => { relogio = setTimeout(() => fim(null), prazo); }),
    ]).finally(() => clearTimeout(relogio));
    if (!extras) return [];
    const { comprimentoM, passoRapidoM: passoM, canais: { ers_kj, mguk_kw } } = extras;
    return [{ numero: v.numero, comprimentoM, passoM, ers_kj, mguk_kw, microsetores_ms: v.microsetores_ms }];
  }))).flat();
  if (lidas.length === 0) return [];
  // O máximo ao longo da pista, que pode ser mais do que o da meta (`bateriaCheia`): as frases dizem de qual falam.
  const cheiaKj = lidas.flatMap((v) => v.ers_kj ?? []).reduce<number>((a, x) => Math.max(a, x ?? 0), bateriaCheia(linhas) * 1000);
  const rs = retas(limpas, lidas[0].comprimentoM, numerosOficiais(s.jogo, s.condicoes));
  const factos = factosRetas(rs, lidas.filter((v) => v.comprimentoM === lidas[0].comprimentoM), cheiaKj, eCorrida(s));
  // Se faltou algum ficheiro, da próxima tenta-se outra vez.
  if (memoria && lidas.length === escolhidas.size) {
    for (const [k, x] of memoria) if (x.ate <= Date.now() || memoria.size >= MAX_GUARDADAS) memoria.delete(k);
    memoria.set(chave, { ate: Date.now() + VALE_MS, factos });
  }
  return factos;
}

/** O contexto completo: a sessão, os factos da equipa, as decisões anteriores e os programas. */
export async function montarContexto(
  supabase: ClienteConfirmado, userId: string, sessao: string, s: SessaoDebrief, dep: DependenciasContexto,
  // Só os testes mudam estes dois.
  { desde, prazo = PRAZO_FICHEIRO_MS }: { desde?: string | null; prazo?: number } = {},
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
    lerLeiturasEquipa(supabase, userId, sessao, desde),
    dep.frases(),
  ]);
  // Os extras da volta vêm à parte da volta e só depois de o piloto aceitar o texto que os descreve: numa
  // sessão recente, não haver nenhum não prova que não se mediram. Fica "não se sabe", sem "sem dados".
  const aChegar = lidas.extras === false && podemChegar(s);
  const leituras = aChegar ? { ...lidas, extras: undefined } : lidas;
  const laps = s.laps.map((v) => ({ ...v, anulada_m: anuladas.get(v.numero) ?? null }));
  const porOrdem = [...laps].sort((a, b) => a.numero - b.numero);
  const pista = rotuloPista(s.pista, "track id {id} (name unknown)", "en", s.jogo);
  const dados = { jogo: s.jogo, tipo_sessao: s.tipo_sessao, condicoes: s.condicoes, voltas: laps, frases, ...leituras };
  let equipa = factosEquipa(dados);
  const limpas = voltasLimpas(leituras.consumo, porOrdem, equipa.factos);
  if (dep.extras && leituras.linhasCarro) {
    const retas = await factosDasRetas({ ...dep, extras: dep.extras }, userId, sessao, s, leituras.linhasCarro, limpas, prazo);
    if (retas.length > 0) equipa = factosEquipa({ ...dados, retas });
  }
  const plano = planoSessao({ jogo: s.jogo, tipo_sessao: s.tipo_sessao, condicoes: s.condicoes, voltas: porOrdem, leituras, factos: equipa.factos });
  const decisoes = ((anteriores ?? []) as unknown as (DecisaoAnterior & { sessions: { condicoes: unknown } })[])
    .map((d) => ({ tipo: d.tipo, texto: d.texto, created_at: d.created_at, condicoes: d.sessions.condicoes }));
  const partes = [
    contextoSessao({ ...s, laps }, pista, decisoes, grelhaMicrosetores(laps), curvasMedidas(porOrdem, limpas, naParagem(equipa.factos))),
    factosParaModelo(equipa, dep.campos),
    ...(plano ? [notaPlano(plano, (i) => i.en, "; "), ondeSeMuda(s)] : []),
    aChegar ? A_CHEGAR : "",
    programas,
  ];
  return {
    contexto: partes.filter((p) => p !== "").join("\n\n"), equipa, pista,
    voltas: laps, leituras, anteriores: decisoes, programas, aChegar, plano,
  };
}
