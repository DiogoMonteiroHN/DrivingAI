import "server-only";
import type { ClienteConfirmado } from "./supabase-cliente";
import type { Dictionary } from "@/i18n/dictionaries";
import { FUSO, HTML_LANG, SEP_DECIMAL, type Locale } from "@/i18n/config";
import {
  amostrar, bateCerto, completa, condicaoCrua, curvasLadoALado, diferencaAcumulada, falhas, mapaPorDistancia, mediasPorComposto,
  mesmaPista, numerosDaVolta, parPorDefeito, passoDaGrelha, trocosDoPar, type Consumo,
} from "./avancado";
import { ondeAnulada, textoAnulada, zonasDaSessao } from "./anulada";
import { lerAnuladas } from "./anulada-dados";
import {
  aQueAbre, comprimirPar, maisRapidas, type Arranque, type Canais, type ErroPar, type LadoVolta, type MapaAvancado, type OpcaoFora, type Par, type Referencia, type RespostaPar,
} from "./avancado-grafico";
import { carroConhecido, categoriaConfirmada, rotuloCarro } from "./carros";
import { voltasDeCategoriaCerta } from "./carros-dados";
import { lerFicheiro, type OpcaoDuelo } from "./duelo-dados";
import { analisar, claros, fecho, frases, resumo } from "./engenheiro-ve";
import { haExtras, rivalDaVolta } from "./extras-dados";
import { podemChegar } from "./extras-ecra";
import { amostrasDoRival } from "./extras-rival";
import { escolherMapa, numerosOficiais } from "./mapa";
import { ficheiroDaVoltaAberta, type VoltaAberta } from "./voltas-abertas-dados";

// Modo avançado de uma sessão: as leituras. Tudo com a sessão do piloto (RLS), nunca com
// service_role. De outros pilotos só sai o nome público, o tempo e a telemetria que o Duelo e as
// voltas abertas já mostram: nunca setup, combustível, flashbacks, setores nem caminhos.

type Volta = {
  id: string; numero: number; tempo_ms: number | null; valida: boolean; ficheiro_storage: string | null;
  s1_ms: number | null; s2_ms: number | null; s3_ms: number | null; mapa: unknown;
  corner_metrics: { curva: number; travagem_m: number | null; vmin_kmh: number | null; aceleracao_m: number | null }[];
};
export type Contexto = {
  supabase: ClienteConfirmado; userId: string; lang: Locale; d: Dictionary;
  sessao: { id: string; created_at: string; jogo: string; pista: string; carro: string; tipo_sessao: string };
  /** A condição com que se procuram voltas fora desta sessão. `null`: não se sabe a condição ou
   *  o carro, e só se comparam voltas desta (podia ser seco contra chuva, ou F1 contra F2). */
  condicao: ReturnType<typeof condicaoCrua>;
  /** As curvas têm os números oficiais do circuito. */
  oficiais: boolean;
  /** Sabe-se a categoria do carro desta sessão. */
  categoria: boolean;
  voltas: Volta[];
};
type Ficheiro = NonNullable<Awaited<ReturnType<typeof lerFicheiro>>>;

/** Sessões minhas onde se procura a melhor volta, e quantas voltas de cada tipo se mostram. */
const MAX_SESSOES = 100;
const MAX_MINHAS = 8;
const MAX_ABERTAS = 10;
/** O máximo que `voltas_abertas` devolve: as mais rápidas da pista, de todos os carros e
 *  condições. Cheia e sem nenhuma que sirva, não se sabe se há outras. */
const ABERTAS_LIDAS = 100;
/** Voltas da mesma sessão tão longe uma da outra que o carro já não é o mesmo (aviso). */
const VOLTAS_LONGE = 5;
const CAMPOS_VOLTA = "id, numero, tempo_ms, valida, ficheiro_storage, s1_ms, s2_ms, s3_ms";

/** A sessão, se for deste piloto. `null`: não existe ou é de outro (não se distingue). */
export async function lerContexto(supabase: ClienteConfirmado, userId: string, id: string, lang: Locale, d: Dictionary): Promise<Contexto | "erro" | null> {
  const { data, error } = await supabase
    .from("sessions")
    .select(`id, created_at, jogo, pista, carro, tipo_sessao, condicoes, laps(${CAMPOS_VOLTA}, mapa, corner_metrics(curva, travagem_m, vmin_kmh, aceleracao_m))`)
    .eq("id", id)
    .eq("user_id", userId)
    .maybeSingle();
  if (error) return "erro";
  if (!data) return null;
  const { laps, condicoes, ...sessao } = data as unknown as Contexto["sessao"] & { laps: Volta[]; condicoes: unknown };
  return {
    supabase, userId, lang, d, sessao, condicao: carroConhecido(sessao.carro) ? condicaoCrua(condicoes) : null,
    oficiais: numerosOficiais(sessao.jogo, condicoes), categoria: categoriaConfirmada(sessao.jogo, sessao.carro, condicoes),
    voltas: [...laps].sort((a, b) => a.numero - b.numero),
  };
}

/** Só a sessão atual tem a certeza do mesmo carro: no F1 25 a app sabe a categoria (F1 2026,
 *  F2…), mas não a equipa. */
const semEquipa = (c: Contexto) => c.sessao.jogo === "f1-25";
/** As outras sessões têm sempre a mesma chave do carro (`carro`), mas a de F1 nem sempre diz a
 *  verdade: só se afirma a categoria com as duas confirmadas. */
const mesmaCategoria = (c: Contexto, condicoes: unknown) => c.categoria && categoriaConfirmada(c.sessao.jogo, c.sessao.carro, condicoes);
const nomeDoCarro = (c: Contexto) => rotuloCarro(c.sessao.carro, c.lang, c.sessao.jogo);

type MinhaSessao = { id: string; created_at: string; condicoes: unknown; laps: (Omit<Volta, "mapa" | "corner_metrics">)[] };

const servem = (l: { valida: boolean; tempo_ms: number | null; ficheiro_storage: string | null }) =>
  l.valida && !!l.tempo_ms && l.tempo_ms > 0 && !!l.ficheiro_storage;

/** A minha melhor volta válida em cada outra sessão igual (jogo, pista, carro e condição), da mais
 *  rápida para a mais lenta. `null`: falhou. */
async function minhasOutras(c: Contexto): Promise<OpcaoFora[] | null> {
  if (!c.condicao) return [];
  const { data, error } = await c.supabase
    .from("sessions")
    .select(`id, created_at, condicoes, laps(${CAMPOS_VOLTA})`)
    .eq("user_id", c.userId)
    .eq("jogo", c.sessao.jogo)
    .eq("pista", c.sessao.pista)
    .eq("carro", c.sessao.carro)
    .neq("id", c.sessao.id)
    .eq("laps.valida", true)
    .gt("laps.tempo_ms", 0)
    .not("laps.ficheiro_storage", "is", null)
    .order("created_at", { ascending: false })
    .order("tempo_ms", { referencedTable: "laps", ascending: true })
    .limit(1, { referencedTable: "laps" })
    .limit(MAX_SESSOES);
  if (error) return null;
  const minhas = ((data ?? []) as unknown as MinhaSessao[])
    .filter((s) => condicaoCrua(s.condicoes)?.valor === c.condicao?.valor && s.laps[0] && servem(s.laps[0]))
    .map((s) => ({
      id: s.laps[0].id, nome: dataCurta(c.lang, s.created_at, true), ms: s.laps[0].tempo_ms as number, mesmaCategoria: mesmaCategoria(c, s.condicoes),
    }));
  return maisRapidas(minhas, MAX_MINHAS);
}

/** As voltas dos colegas que o Duelo já me deixa ver, iguais a esta sessão. `null`: falhou. */
async function dosColegas(c: Contexto): Promise<OpcaoFora[] | null> {
  if (!c.condicao) return [];
  const { data: equipas, error } = await c.supabase.from("team_members").select("team_id").eq("user_id", c.userId).is("left_at", null);
  if (error) return null;
  const respostas = await Promise.all((equipas ?? []).map((e) => c.supabase.rpc("duelo_opcoes", { team: e.team_id as string })));
  if (respostas.some((r) => r.error)) return null;
  const vistas = new Map<string, OpcaoFora>();
  for (const o of respostas.flatMap((r) => (r.data ?? []) as OpcaoDuelo[])) {
    if (o.jogo === c.sessao.jogo && o.pista === c.sessao.pista && o.carro === c.sessao.carro && o.condicao === c.condicao.valor) {
      vistas.set(o.volta_colega, { id: o.volta_colega, nome: o.colega, ms: o.colega_ms, mesmaCategoria: mesmaCategoria(c, null) });
    }
  }
  // O Duelo não diz se a categoria é certa: vê-se na sessão do colega, que a RLS deixa ler. Se
  // falhar, fica por confirmar.
  const porSaber = c.categoria ? [...vistas.values()].filter((o) => !o.mesmaCategoria) : [];
  const certas = await voltasDeCategoriaCerta(c.supabase, porSaber.map((o) => o.id));
  for (const o of porSaber) o.mesmaCategoria = certas.has(o.id);
  return [...vistas.values()].sort((a, b) => a.ms - b.ms);
}

const igualAMinha = (c: Contexto, v: VoltaAberta) =>
  !v.minha && v.jogo === c.sessao.jogo && v.pista === c.sessao.pista && v.carro === c.sessao.carro
  && !!c.condicao && condicaoCrua({ inicio: v.condicao })?.valor === c.condicao.valor;

/** Voltas abertas para estudo de outros pilotos, as de tempo mais perto do meu. `null`: falhou.
 *  `cortada`: a lista da pista veio cheia (podia haver mais). A função da base de dados não diz de
 *  que versão da app é a sessão: numa volta de F1 a categoria fica sempre por confirmar. */
async function abertas(c: Contexto, meuMs: number | null): Promise<{ lista: OpcaoFora[]; cortada: boolean } | null> {
  if (!c.condicao) return { lista: [], cortada: false };
  const { data, error } = await c.supabase.rpc("voltas_abertas", { p_jogo: c.sessao.jogo, p_pista: c.sessao.pista, p_limite: ABERTAS_LIDAS });
  if (error) return null;
  const todas = (data ?? []) as VoltaAberta[];
  const lista = todas
    .filter((v) => igualAMinha(c, v))
    .sort((a, b) => (meuMs ? Math.abs(a.tempo_ms - meuMs) - Math.abs(b.tempo_ms - meuMs) : a.tempo_ms - b.tempo_ms))
    .slice(0, MAX_ABERTAS)
    .map((v) => ({ id: v.id, nome: v.autor, ms: v.tempo_ms, mesmaCategoria: mesmaCategoria(c, null) }))
    .sort((a, b) => a.ms - b.ms);
  return { lista, cortada: todas.length >= ABERTAS_LIDAS };
}

/** O consumo das voltas da sessão, lido pela sessão: com os ids de 200 voltas no endereço, o
 *  pedido era recusado. `null`: falhou (não é o mesmo que não haver). */
async function lerConsumo(c: Contexto): Promise<Consumo[] | null> {
  const { data, error } = await c.supabase
    .from("laps")
    .select("id, lap_consumo(combustivel_kg, desgaste_pct, composto)")
    .eq("session_id", c.sessao.id);
  if (error) return null;
  type Linha = { id: string; lap_consumo: Omit<Consumo, "lap_id"> | Omit<Consumo, "lap_id">[] | null };
  return ((data ?? []) as unknown as Linha[]).flatMap((l) => {
    const x = Array.isArray(l.lap_consumo) ? l.lap_consumo[0] : l.lap_consumo;
    return x ? [{ lap_id: l.id, ...x }] : [];
  });
}

function dataCurta(lang: Locale, iso: string, comHora = false): string {
  const d = new Date(iso);
  const outroAno = d.getUTCFullYear() !== new Date().getUTCFullYear();
  return new Intl.DateTimeFormat(HTML_LANG[lang], {
    day: "numeric", month: "short", ...(outroAno ? { year: "numeric" } : {}), ...(comHora ? { hour: "2-digit", minute: "2-digit" } : {}), timeZone: FUSO[lang],
  }).format(d);
}

/** A volta de comparação já com a telemetria. Volta a confirmar tudo: o pedido só traz um id. */
type Comparada = {
  nome: string; naFrase: string; tempoMs: number | null; setores: Setores | null; numero: number | null; mesmaCategoria: boolean;
  ficheiro: Pick<Ficheiro, "amostras" | "boxes" | "comprimentoM">;
  /** Só num rival da mesma sessão: o pneu e a validade da volta dele, e de quantos em quantos metros se mediu. */
  rival?: { composto: number | null; anulada: boolean; passoM: number };
};
type Setores = (number | null)[];

const setoresDe = (v: Pick<Volta, "s1_ms" | "s2_ms" | "s3_ms">): Setores | null =>
  v.s1_ms || v.s2_ms || v.s3_ms ? [v.s1_ms, v.s2_ms, v.s3_ms] : null;

async function lerComparada(c: Contexto, a: Volta, ref: Referencia): Promise<Comparada | ErroPar> {
  const { nomes } = c.d.conta.avancado;
  if (ref.origem === "s") {
    const v = c.voltas.find((x) => x.id === ref.id);
    if (!v || v.id === a.id || !servem(v)) return "naoEncontrada";
    const ficheiro = await lerFicheiro(c.supabase, v.ficheiro_storage);
    return ficheiro ? {
      nome: nomes.s.replace("{n}", String(v.numero)), naFrase: nomes.naFrase.s.replace("{n}", String(v.numero)),
      tempoMs: v.tempo_ms as number, setores: setoresDe(v), numero: v.numero, mesmaCategoria: true, ficheiro,
    } : "semFicheiro";
  }
  if (ref.origem === "r") {
    const r = await rivalDaVolta(c, a, ref.id);
    return r ? {
      nome: r.nome, naFrase: r.naFrase, tempoMs: r.rival.tempoMs, setores: r.setores, numero: null, mesmaCategoria: true,
      ficheiro: { amostras: amostrasDoRival(r.rival, r.passoM), boxes: r.rival.boxes, comprimentoM: r.comprimentoM },
      rival: { composto: r.composto, anulada: r.rival.anulada, passoM: r.passoM },
    } : "naoEncontrada";
  }
  if (!c.condicao) return "naoEncontrada";
  if (ref.origem === "m") {
    const { data } = await c.supabase
      .from("laps")
      .select(`${CAMPOS_VOLTA}, sessions!inner(id, created_at, user_id, jogo, pista, carro, condicoes)`)
      .eq("id", ref.id)
      .eq("user_id", c.userId)
      .maybeSingle();
    const v = data as unknown as (Volta & { sessions: Contexto["sessao"] & { condicoes: unknown } }) | null;
    if (!v || !servem(v) || v.sessions.id === c.sessao.id || v.sessions.jogo !== c.sessao.jogo || v.sessions.pista !== c.sessao.pista
      || v.sessions.carro !== c.sessao.carro || condicaoCrua(v.sessions.condicoes)?.valor !== c.condicao.valor) return "naoEncontrada";
    const ficheiro = await lerFicheiro(c.supabase, v.ficheiro_storage);
    const data_ = dataCurta(c.lang, v.sessions.created_at);
    return ficheiro ? {
      nome: nomes.m.replace("{data}", data_), naFrase: nomes.naFrase.m.replace("{data}", data_),
      tempoMs: v.tempo_ms as number, setores: setoresDe(v), numero: null, mesmaCategoria: mesmaCategoria(c, v.sessions.condicoes), ficheiro,
    } : "semFicheiro";
  }
  const deOutro = (o: Omit<OpcaoFora, "id">, ficheiro: Ficheiro | null): Comparada | ErroPar => ficheiro ? {
    nome: o.nome, naFrase: nomes.naFrase.outro.replace("{nome}", () => o.nome), tempoMs: o.ms, setores: null, numero: null,
    mesmaCategoria: o.mesmaCategoria, ficheiro,
  } : "semFicheiro";
  if (ref.origem === "e") {
    const o = (await dosColegas(c))?.find((x) => x.id === ref.id);
    if (!o) return "naoEncontrada";
    const { data } = await c.supabase.from("laps").select("ficheiro_storage").eq("id", o.id).maybeSingle();
    return deOutro(o, await lerFicheiro(c.supabase, (data as { ficheiro_storage: string | null } | null)?.ficheiro_storage ?? null));
  }
  const { data } = await c.supabase.rpc("volta_aberta", { p_volta: ref.id }).maybeSingle();
  const v = data as VoltaAberta | null;
  if (!v || !igualAMinha(c, v)) return "naoEncontrada";
  return deOutro({ nome: v.autor, ms: v.tempo_ms, mesmaCategoria: mesmaCategoria(c, null) }, await ficheiroDaVoltaAberta(c.supabase, v.id));
}

const falha = (erro: ErroPar): RespostaPar => ({ par: null, erro, mapa: null });

/** Duas voltas (ou só uma, com `ref` a null) prontas a desenhar. */
export async function carregarPar(c: Contexto, idA: string, ref: Referencia | null): Promise<RespostaPar> {
  const t = c.d.conta.avancado;
  const sep = SEP_DECIMAL[c.lang];
  const a = c.voltas.find((v) => v.id === idA);
  if (!a) return falha("naoEncontrada");
  const [fa, b, compostos, anuladas] = await Promise.all([
    lerFicheiro(c.supabase, a.ficheiro_storage),
    ref ? lerComparada(c, a, ref) : null,
    ref?.origem === "s" || ref?.origem === "m" || ref?.origem === "r"
      ? c.supabase.from("lap_consumo").select("lap_id, composto").in("lap_id", ref.origem === "r" ? [a.id] : [a.id, ref.id]).then((r) => (r.data ?? []) as { lap_id: string; composto: number | null }[])
      : [],
    a.valida ? null : lerAnuladas(c.supabase, c.sessao.id),
  ]);
  if (typeof b === "string") return falha(b);
  if (!fa || fa.amostras.length < 2 || (b && b.ficheiro.amostras.length < 2)) return falha("semFicheiro");
  const fb = b?.ficheiro ?? null;
  if (fb && !mesmaPista(fa.comprimentoM, fb.comprimentoM)) return falha("outraPista");
  const comprimentoM = Math.min(fa.comprimentoM, fb?.comprimentoM ?? Infinity);
  const passo = passoDaGrelha(comprimentoM);
  const [sa, sb] = [fa.amostras, fb?.amostras ?? null];

  const escolhido = escolherMapa(c.voltas)?.mapa ?? null;
  const { trocos, daSessao: numeracaoDaSessao } = trocosDoPar(c.voltas, sb ?? sa, comprimentoM, c.oficiais);
  const curvas = curvasLadoALado(sa, sb, trocos);

  const canais = (g: Canais): Canais => ({ v: g.v, ac: g.ac, tr: g.tr, mu: g.mu, vo: g.vo });
  const [ga, gb] = [amostrar(sa, comprimentoM, passo), sb && amostrar(sb, comprimentoM, passo)];
  const dif = gb && diferencaAcumulada(ga.t, gb.t);
  const totalMs = b?.tempoMs && a.tempo_ms ? a.tempo_ms - b.tempoMs : null;
  const inteiras = completa(sa, comprimentoM) && (!sb || completa(sb, comprimentoM));
  const bate = !dif || !inteiras || bateCerto(dif, totalMs);

  const nomeA = t.nomes.s.replace("{n}", String(a.numero));
  const fraseA = t.nomes.naFrase.s.replace("{n}", String(a.numero));
  const maiuscula = (s: string) => s.charAt(0).toLocaleUpperCase(HTML_LANG[c.lang]) + s.slice(1);
  const doConsumo = (id: string) => compostos.find((l) => l.lap_id === id)?.composto;
  const nomePneu = (x: number | null | undefined) =>
    x == null ? null : { x, nome: (c.d.conta.estilo.compostos as Record<string, string>)[String(x)] ?? null };
  const [pa, pb] = [nomePneu(doConsumo(a.id)), ref && nomePneu(b?.rival ? b.rival.composto : doConsumo(ref.id))];
  const semFalhas = (quem: string, s: typeof sa) => {
    const m = falhas(s, comprimentoM).reduce((x, [p, q]) => x + q - p, 0);
    return m > 0 ? [t.avisos.incompleta.replace("{v}", () => maiuscula(quem)).replace("{m}", String(m))] : [];
  };
  // Onde o jogo anulou a volta, dito como na tabela das voltas (e com as mesmas curvas).
  const onde = anuladas && textoAnulada(ondeAnulada(anuladas.get(a.numero), zonasDaSessao(c.voltas)), c.d.conta.sessoes.anulada, sep);
  const avisos = [
    ...(a.valida ? [] : [`${t.avisos.anulada.replace("{v}", fraseA)}${onde ? ` ${onde}.` : ""}`]),
    ...(b?.rival?.anulada ? [t.avisos.anulada.replace("{v}", b.naFrase)] : []),
    ...(fa.boxes ? [t.avisos.boxes.replace("{v}", maiuscula(fraseA))] : []),
    ...(b && fb?.boxes ? [t.avisos.boxes.replace("{v}", () => maiuscula(b.naFrase))] : []),
    ...semFalhas(fraseA, sa),
    ...(b && sb ? semFalhas(b.naFrase, sb) : []),
    ...(bate ? [] : [t.avisos.oficial]),
    ...(b && b.numero === null && !b.rival && semEquipa(c) ? [b.mesmaCategoria ? t.avisos.equipa.replace("{carro}", nomeDoCarro(c)) : t.avisos.categoria] : []),
    ...(b && pa?.nome && pb?.nome && pa.x !== pb.x
      ? [t.avisos.pneus.replace("{a}", fraseA).replace("{b}", b.naFrase).replace("{ca}", pa.nome.toLocaleLowerCase()).replace("{cb}", pb.nome.toLocaleLowerCase())] : []),
    ...(b?.numero != null && Math.abs(a.numero - b.numero) >= VOLTAS_LONGE
      ? [t.avisos.longe.replace("{n}", String(Math.abs(a.numero - b.numero)))] : []),
    ...(curvas.length ? [] : [t.avisos.semCurvas]),
  ];

  // Frases só com as duas voltas inteiras, sem passagem pelas boxes e a bater com o tempo oficial.
  const conclui = !!sb && inteiras && bate && !fa.boxes && !fb?.boxes;
  const todos = conclui && sb ? analisar(sa, sb, curvas, comprimentoM, b?.rival?.passoM) : [];
  const ditos = claros(todos);
  const cabeca = b && totalMs !== null ? resumo(totalMs, fraseA, b.naFrase, t.resumo, sep) : null;
  const fim = !b ? null : conclui ? fecho(todos, ditos, t.resumo, sep) : bate ? t.engenheiro.semConclusao : null;

  const lado = (nome: string, tempoMs: number | null, setores: Setores | null, s: typeof sa): LadoVolta =>
    ({ nome, tempoMs, setores, numeros: numerosDaVolta(s, comprimentoM) });
  const par: Par = {
    a: { id: a.id, ...lado(nomeA, a.tempo_ms, setoresDe(a), sa) },
    b: b && ref && sb ? { ref, ...lado(b.nome, b.tempoMs, b.setores, sb) } : null,
    passo, comprimentoM: Math.round(comprimentoM),
    canaisA: canais(ga), canaisB: gb && canais(gb), dif, totalMs, curvas, numeracaoDaSessao,
    resumo: [cabeca, fim].filter(Boolean).join(" ") || null, frases: frases(ditos, t.frases, sep), avisos,
  };
  const mapa: MapaAvancado | null = escolhido
    && mapaPorDistancia(escolhido, comprimentoM, new Map(numeracaoDaSessao ? curvas.filter((x) => !x.soNoMapa).map((x) => [x.curva, x.apice]) : []));
  return { par: comprimirPar(par), erro: null, mapa };
}

/** A primeira resposta: as voltas que se podem escolher, o consumo e o par que abre. */
export async function carregarArranque(c: Contexto): Promise<Arranque> {
  const t = c.d.conta.avancado;
  const minhas = c.voltas.filter(servem).map((v) => v.tempo_ms as number);
  const [m, e, o, consumo, extras] = await Promise.all([
    minhasOutras(c), dosColegas(c), abertas(c, minhas.length ? Math.min(...minhas) : null),
    lerConsumo(c), haExtras(c),
  ]);
  const defeito = parPorDefeito(c.voltas);
  const minha = aQueAbre(m ?? []);
  const ref: Referencia | null = defeito?.b ? { origem: "s", id: defeito.b } : minha ? { origem: "m", id: minha.id } : null;
  let par: RespostaPar = defeito ? await carregarPar(c, defeito.a, ref) : { par: null, erro: null, mapa: null };
  if (defeito && par.erro === "semFicheiro") {
    // Um dos dois ficheiros não se lê: abre com o que se ler, sozinho, e diz porquê.
    for (const id of [defeito.b, defeito.a]) {
      const so = id && !par.par ? await carregarPar(c, id, null) : null;
      if (so?.par) par = { ...so, par: { ...so.par, avisos: [t.comparar.semFicheiro, ...so.par.avisos] } };
    }
  }
  const numero = new Map(c.voltas.map((v) => [v.id, v.numero]));
  const condicoes = c.d.conta.progresso.condicoes as Record<string, string>;
  const { separadores, comparar, engenheiro, graficos, curvas, numeros, consumo: tConsumo, falta, aChegar } = t;
  const osm = c.d.conta.sessoes.mapa.real;
  const fora = { m: m ?? [], e: e ?? [], o: o?.lista ?? [] };
  // Afirma-se a categoria só quando é certa em tudo o que se oferece.
  const certa = c.categoria && Object.values(fora).flat().every((x) => x.mesmaCategoria);
  const iguais = !semEquipa(c) ? comparar.iguais
    : certa ? comparar.iguaisSemEquipa.replace("{carro}", nomeDoCarro(c)) : comparar.iguaisSemCategoria;
  return {
    textos: { separadores, comparar, engenheiro, graficos, curvas, numeros, consumo: tConsumo, falta, aChegar },
    compostos: consumo?.length ? (c.d.conta.estilo.compostos as Record<string, string>) : {},
    voltas: c.voltas.map((v) => ({ id: v.id, n: v.numero, ms: v.tempo_ms, valida: v.valida, tele: !!v.ficheiro_storage })),
    fora,
    contexto: c.condicao
      ? iguais.replace("{c}", (condicoes[c.condicao.valor] ?? c.condicao.valor).toLocaleLowerCase())
      : carroConhecido(c.sessao.carro) ? comparar.semCondicao : comparar.semCarro,
    condicaoConhecida: !!c.condicao,
    falhaMinhas: m === null,
    falhaOutros: e === null || o === null,
    abertasCortadas: o?.cortada ?? false,
    osm: c.oficiais ? { contribuidores: osm.contribuidores, dados: osm.dados, dadosCurvas: osm.dadosCurvas } : null,
    consumo: consumo && {
      linhas: consumo.map((x) => ({ n: numero.get(x.lap_id) ?? 0, composto: x.composto, kg: x.combustivel_kg, pct: x.desgaste_pct })).sort((x, y) => x.n - y.n),
      medias: mediasPorComposto(consumo),
    },
    extras,
    podemChegar: podemChegar(c.sessao),
    ...par,
  };
}
