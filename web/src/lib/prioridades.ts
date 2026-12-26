/** O resumo da corrida, o que correu bem e as 2 ou 3 coisas que mais valem a pena, decididos aqui e nunca
 *  pela IA: usam-nos o cartão da equipa, o debrief escrito e a conversa por voz. Só com o que está medido;
 *  quando não se mediu quanto tempo uma coisa vale, diz-se isso em vez de se prometer.
 *  Funções puras (node --test). */
import { ondeAnulada, zonasDaSessao } from "./anulada.ts";
import { jogosDePneus, type LinhaCarro } from "./carro-factos.ts";
import { ajuda, comTempo, curvaMelhor, curvasMedidas, type DiferencaCurva, ganhosPorCurva, setorAGanhar, voltaMaisRapida } from "./curva-ganhar.ts";
import { mediana, type VoltaDebrief } from "./debrief.ts";
import {
  aplanar, comConsumo, curto, eCorrida, type Facto, factoEmIngles, type LeiturasEquipa, naParagem, podeTerChovido, POUCAS_VOLTAS,
  setupsDoPiloto, veIncidentes, vezes, voltasLimpas,
} from "./equipa-factos.ts";
import { numerosOficiais } from "./mapa.ts";
import { grelhaMicrosetores } from "./microsetores.ts";

// ---- As prioridades --------------------------------------------------------------------------

export type Area = "regras" | "conducao" | "pneus" | "combustivel" | "bateria" | "contactos";
export type Prioridade = {
  area: Area; facto: Facto;
  /** O tempo por volta que se mediu (ms); null: não se mediu quanto vale. */
  ms: number | null;
};
export const MAX_PRIORIDADES = 3;
/** Contactos para serem assunto: três ou mais, e pelo menos um por cada quatro voltas. */
const MIN_CONTACTOS = 3;
const VOLTAS_POR_CONTACTO = 4;
/** Em que parte das voltas se tem de ver uma coisa que não tem tempo medido; as voltas que o jogo cortou, também. */
const MIN_PARTE = 0.2;
/** O que se mediu só vem primeiro a partir disto por volta: menos do que isto quase não se sente, e fica para depois
 *  do que se viu na corrida toda. A escolha é nossa, por afinar com pilotos. */
const MIN_PRIMEIRO_MS = 100;
/** O combustível a mais só é assunto a partir do que gastam duas voltas (para lá da volta de margem). Também é
 *  escolha nossa: não se mediu quanto tempo custa cada quilo. */
const MIN_VOLTAS_A_MAIS = 2;

/** Por ordem: o que o jogo tira (penalizações ou, fora da corrida, voltas cortadas); o que tem tempo medido que se
 *  sinta, do maior para o menor; o que não tem, pela parte das voltas em que se viu; o que se mediu e é pouco; e os
 *  contactos, que não se sabe em que voltas foram nem de quem foi a culpa. Uma por área, três no máximo. */
export function prioridades(factos: Facto[], { voltas, corrida }: { voltas: number; corrida: boolean }): Prioridade[] {
  const de = (area: Area, chave: Facto["chave"], tempo?: (v: (nome: string) => number) => number): Prioridade[] => {
    const facto = factos.find((f) => f.chave === chave);
    return facto ? [{ area, facto, ms: tempo ? Math.round(tempo((nome) => Number(facto.valores[nome]))) : null }] : [];
  };
  const v = (p: Prioridade, nome: string) => Number(p.facto.valores[nome] ?? 0);
  const parte = (p: Prioridade) => (p.facto.valores.total === undefined ? 1 : v(p, "n") / v(p, "total"));
  const todas = [
    ...de("regras", "penalizacoes"),
    ...de("regras", "voltas_anuladas").filter((p) => !corrida && v(p, "cortadas") > 0 && v(p, "cortadas") >= MIN_PARTE * voltas),
    ...de("conducao", "curva_perde", (x) => x("ms")),
    // Cada volta perde isto para a anterior: em média, face à primeira do jogo de pneus, metade do caminho.
    ...de("pneus", "ritmo_stint", (x) => (x("ms") * (x("ate") - x("de"))) / 2),
    ...de("bateria", "reta_tempo", (x) => x("ms")),
    ...[...de("bateria", "reta_vazia"), ...de("bateria", "bateria_vazia")].filter((p) => parte(p) >= MIN_PARTE),
    ...de("combustivel", "combustivel_partida").filter((p) => v(p, "aMais") >= MIN_VOLTAS_A_MAIS),
    ...de("contactos", "contactos").filter((p) => v(p, "n") >= MIN_CONTACTOS && v(p, "n") * VOLTAS_POR_CONTACTO >= voltas),
  ];
  const vez = ({ area, ms }: Prioridade) => (area === "regras" ? 0 : area === "contactos" ? 4 : ms === null ? 2 : ms >= MIN_PRIMEIRO_MS ? 1 : 3);
  todas.sort((a, b) => vez(a) - vez(b) || (b.ms ?? parte(b)) - (a.ms ?? parte(a)));
  return todas.filter((p, i) => todas.findIndex((x) => x.area === p.area) === i).slice(0, MAX_PRIORIDADES);
}

// ---- O resumo da corrida ---------------------------------------------------------------------

export type FactoCorrida = { chave: "corrida_resumo" | "corrida_incidentes" | "corrida_partes" | "setup_corrida"; valores: Facto["valores"] };
/** O que se leu da sessão; `voltas` por ordem. */
export type DadosPlano = {
  jogo: string; tipo_sessao: string; condicoes: unknown; voltas: VoltaDebrief[]; leituras: LeiturasEquipa; factos: Facto[];
};

/** Duas voltas seguidas que juntas perdem isto podem ter uma paragem lá dentro; com a primeira da corrida
 *  pelo meio, que já perde no arranque, tem de ser o dobro. */
const PARAGEM_MS = 12_000;
/** Menos diferença do que isto (entre duas partes da corrida, numa curva, da volta ideal para a melhor) não se nota:
 *  não é coisa que se conte. */
const MIN_NOTA_MS = 100;

/** As voltas em cujo fim parou nas boxes. null: não se sabe, e não se diz quantas foram. */
function paragens({ jogo, voltas, leituras, factos }: DadosPlano): number[] | null {
  const linhas = new Map((leituras.linhasCarro ?? []).map((l) => [l.numero, l]));
  if (jogo === "f1-25" && voltas.every((v) => linhas.has(v.numero))) {
    const vistas = dasBoxes(voltas.map((v) => linhas.get(v.numero)!));
    if (vistas !== "faltam medidas") return vistas;
  }
  // Sem os dados do carro só se sabe das que trocaram de composto, e só se nenhuma outra pode ter havido.
  if (factos.some((f) => f.chave === "mudou_pneus")) return null;
  const sabidas = factos.filter((f) => f.chave === "paragem").map((f) => Number(f.valores.de));
  const parou = naParagem(factos);
  // Passou pelas boxes noutra volta: essa não se sabe o que foi.
  if ([...linhas.values()].some((l) => l.carro.boxes && !parou(l.numero))) return null;
  const medidas = comConsumo(leituras.consumo);
  const tipica = mediana(voltas.filter((v) => v.valida && comTempo(v)).map((v) => v.tempo_ms!)) ?? 0;
  const talvez = voltas.slice(1).some((b, i) => {
    const a = voltas[i];
    if ([a, b].some((v) => parou(v.numero) || medidas.has(v.numero))) return false;
    return !comTempo(a) || !comTempo(b) || a.tempo_ms + b.tempo_ms - 2 * tipica >= PARAGEM_MS * (i === 0 ? 2 : 1);
  });
  return sabidas.length === 0 || talvez ? null : sabidas;
}

/** Entra numa volta e sai na seguinte, com outro jogo de pneus. Tudo o resto (passar pelas boxes sem trocar,
 *  acabar lá, pneus trocados com a corrida parada) não se sabe o que foi: null. Se faltar uma medida dos pneus
 *  não é que não bata certo: vê-se de outra maneira. */
function dasBoxes(linhas: LinhaCarro[]): number[] | null | "faltam medidas" {
  const jogos = jogosDePneus(linhas);
  if (jogos.flat().length !== linhas.length) return "faltam medidas";
  const trocas = jogos.slice(0, -1).map((j) => j.at(-1)!.numero);
  const nasBoxes = linhas.filter((l) => l.carro.boxes).map((l) => l.numero);
  return nasBoxes.join() === trocas.flatMap((n) => [n, n + 1]).join() ? trocas : null;
}

/** As frases da corrida: quantas voltas e paragens (se se viu acabar), os incidentes, antes e depois da paragem, e o
 *  setup. */
export function resumoCorrida(d: DadosPlano): FactoCorrida[] {
  const { voltas, leituras } = d;
  if (!eCorrida(d) || voltas.length === 0) return [];
  const factos: FactoCorrida[] = [];
  const completa = voltas.every((v, i) => v.numero === i + 1);
  const paragem = completa ? paragens(d) : null;
  // Numa corrida que não se viu acabar, as voltas gravadas não são as da corrida.
  if (paragem && leituras.resumo?.terminou === true) factos.push({ chave: "corrida_resumo", valores: { n: voltas.length, p: paragem.length, voltas: paragem.join(",") } });
  if (leituras.resumo && veIncidentes(d.jogo)) {
    factos.push({ chave: "corrida_incidentes", valores: { contactos: leituras.resumo.contactos, penalizacoes: leituras.resumo.penalizacoes } });
  }
  // Com mais do que uma paragem não há "antes" e "depois"; com chuva a pista muda por si.
  if (paragem?.length === 1 && !podeTerChovido({ ...d, ...leituras })) {
    const [n] = paragem;
    const limpas = voltasLimpas(leituras.consumo, voltas, d.factos).filter(comTempo).filter((v) => v.numero !== n && v.numero !== n + 1);
    const [antes, depois] = [limpas.filter((v) => v.numero < n), limpas.filter((v) => v.numero > n)].map((vs) => vs.map((v) => v.tempo_ms));
    const ms = antes.length >= POUCAS_VOLTAS && depois.length >= POUCAS_VOLTAS ? mediana(antes)! - mediana(depois)! : 0;
    if (Math.abs(ms) >= MIN_NOTA_MS) factos.push({ chave: "corrida_partes", valores: { ms } });
  }
  // Se mexeu num deles durante a corrida, os do fim não são os de toda.
  const setups = [...setupsDoPiloto(leituras.setups ?? [], d)].sort((a, b) => a.numero - b.numero).map((x) => aplanar(x.setup))
    .map((s) => [s.asa_frente, s.asa_tras, s.reparticao_travoes, s.diferencial_acelerar]).filter((xs) => xs.every((x) => x !== undefined));
  if (setups.length > 0) {
    const [fe, tr, rep, dif] = setups.at(-1)!;
    factos.push({ chave: "setup_corrida", valores: { fe, tr, rep, dif, mudou: setups.some((xs) => String(xs) !== String(setups.at(-1))) ? 1 : 0 } });
  }
  return factos;
}

const segundos = (ms: number) => `${(Math.abs(ms) / 1000).toFixed(1)} s`;
function corridaEmIngles({ chave, valores: v }: FactoCorrida): string {
  switch (chave) {
    case "corrida_resumo":
      return `${vezes(v.n, "lap", "laps")}, ${vezes(v.p, "stop", "stops")}${v.p ? ` (at the end of lap ${String(v.voltas).split(",").join(", ")})` : ""}`;
    case "corrida_incidentes": return `${vezes(v.contactos, "contact", "contacts")} and ${vezes(v.penalizacoes, "penalty", "penalties")}`;
    case "corrida_partes":
      return `typical lap after the stop ${segundos(Number(v.ms))} ${Number(v.ms) > 0 ? "quicker" : "slower"} than before it, on fresher tyres and with less fuel`;
    case "setup_corrida":
      return `${v.mudou ? "by the end they had" : "raced with"} front wing ${curto(Number(v.fe), ".")}, rear wing ${curto(Number(v.tr), ".")}, brake bias ${curto(Number(v.rep), ".")}, on-throttle differential ${curto(Number(v.dif), ".")}`;
  }
}

// ---- O plano da conversa ---------------------------------------------------------------------

/** Uma coisa a dizer: o nome do valor na conversa por voz e a frase em inglês no debrief escrito. */
export type Item = { ref: string; en: string };
export type Plano = {
  corrida: FactoCorrida[];
  /** O que a IA tem de saber antes do resto: se não se viu a corrida acabar. */
  aviso: string;
  resumo: Item[]; correuBem: Item[];
  /** Só se o piloto perguntar: ele sabe quantas voltas deu e com que setup correu. */
  sePerguntar: Item[];
  /** `nome`: o valor que entra a meio do que há a fazer ("19 kg à partida"). */
  prioridades: { p: Prioridade; itens: Item[]; nome?: Item }[];
  /** Há pneus de que falar (o lado que se gastou, com quanto ficou, qual aqueceu). */
  pneus: boolean;
};

const feitoEmIngles = (curva: number, ds: DiferencaCurva[]) => {
  const um = ({ em, x }: DiferencaCurva) => {
    const n = Math.abs(x);
    if (em === "vmin") return `minimum speed ${n} km/h ${x > 0 ? "higher" : "lower"}`;
    return `${em === "fundo" ? "full throttle" : "braking (or lift)"} ${n} m ${x < 0 ? "earlier" : "later"}`;
  };
  return `on their own quickest runs through T${curva}: ${ds.map((d) => `${um(d)}${ajuda(d) ? "" : " (not in their favour)"}`).join(", ")} (it goes together with being quicker there, not proven to be the cause)`;
};

/** Quantas das voltas cortadas se dizem uma a uma. */
const MAX_CORTADAS = 2;

/** Onde o jogo cortou voltas, primeiro as da curva em que cortou mais. */
function cortadas(voltas: VoltaDebrief[]): Item[] {
  const zonas = zonasDaSessao(voltas);
  const onde = voltas.filter((v) => !v.valida).flatMap((v) => {
    const o = ondeAnulada(v.anulada_m, zonas);
    return o && o.tipo !== "inicio" ? [{ numero: v.numero, curva: o.tipo === "curva" ? o.n : null }] : [];
  });
  const vezesNa = (curva: number | null) => (curva === null ? 0 : onde.filter((x) => x.curva === curva).length);
  return onde.sort((a, b) => vezesNa(b.curva) - vezesNa(a.curva) || a.numero - b.numero).slice(0, MAX_CORTADAS)
    .map(({ numero, curva }) => ({ ref: `volta_${numero}_anulada`, en: `lap ${numero} was invalidated ${curva === null ? "away from the known corners" : `around T${curva}`}` }));
}

/** O que se diz da sessão, por esta ordem. null: não há nada medido de que falar. */
export function planoSessao(d: DadosPlano): Plano | null {
  const { voltas, factos } = d;
  const corrida = resumoCorrida(d);
  const daCorrida = (chave: FactoCorrida["chave"]): Item[] => corrida.filter((c) => c.chave === chave).map((c) => ({ ref: chave, en: corridaEmIngles(c) }));
  const dosFactos = (...chaves: Facto["chave"][]): Item[] =>
    chaves.flatMap((c) => factos.filter((f) => f.chave === c)).map((f) => ({ ref: REF_NA_VOZ[f.chave] ?? f.chave, en: factoEmIngles(f) }));

  const emCorrida = eCorrida(d);
  const contam = voltas.filter((v) => v.valida).filter(comTempo);
  const melhor = voltaMaisRapida(voltas);
  const limpas = voltasLimpas(d.leituras.consumo, voltas, factos);
  const parou = naParagem(factos);
  const ganhos = ganhosPorCurva(voltas, limpas, parou, numerosOficiais(d.jogo, d.condicoes));
  const setor = setorAGanhar(voltas);
  const primeiras = prioridades(factos, { voltas: voltas.length, corrida: emCorrida }).map((p): Plano["prioridades"][number] => {
    const { chave, valores } = p.facto;
    const itens = dosFactos(chave, ...(COM_ESTE[chave] ?? []));
    if (chave === "voltas_anuladas") return { p, itens: [...itens, ...cortadas(voltas)] };
    if (chave === "combustivel_partida") return { p, itens, nome: { ref: "combustivel_partida_nome", en: `${valores.chega} kg` } };
    if (chave !== "curva_perde") return { p, itens };
    const curva = Number(valores.curva);
    const feito = ganhos(curva);
    return { p, itens: [
      ...itens,
      ...(feito.length ? [{ ref: `curva_${curva}_ganhar`, en: feitoEmIngles(curva, feito) }] : []),
      // Vale mais do que a curva: quem diz que a curva é pouco tem aqui o que falta.
      ...(setor && setor.ms > p.ms! ? [{ ref: "setor_a_ganhar", en: `on the best lap, sector ${setor.setor} was ${segundos(setor.ms)} slower than their own best sector ${setor.setor}` }] : []),
    ] };
  });

  const partes = daCorrida("corrida_partes");
  const maisRapida = corrida.some((c) => c.chave === "corrida_partes" && Number(c.valores.ms) > 0);
  const gravadas: Item[] = voltas.length ? [{ ref: "voltas", en: `${vezes(voltas.length, "lap", "laps")} recorded` }] : [];
  const daCorridaToda = corrida.some((c) => c.chave === "corrida_resumo") ? daCorrida("corrida_resumo") : gravadas;
  const terminou = d.leituras.resumo?.terminou;
  const aconteceu = emCorrida ? [...(terminou === false ? gravadas : []), ...daCorrida("corrida_incidentes"), ...dosFactos("dano_asa_frente"), ...(maisRapida ? [] : partes)] : [];

  const ideal = grelhaMicrosetores(voltas);
  const tipica = contam.length >= POUCAS_VOLTAS ? mediana(contam.map((v) => v.tempo_ms)) : null;
  const foraDaCorrida = [
    ...(ideal && melhor && ideal.voltas.length >= 2 && melhor.tempo_ms - ideal.ideal >= MIN_NOTA_MS
      ? [{ ref: "ideal_face_melhor", en: `ideal lap (the best bits of different laps, a ceiling) ${segundos(melhor.tempo_ms - ideal.ideal)} quicker than the best one` }] : []),
    ...(primeiras.some(({ p }) => p.facto.chave === "voltas_anuladas") ? [] : dosFactos("voltas_anuladas")),
  ];
  const contaram = [
    ...(contam.length ? [{ ref: "voltas_validas", en: `${vezes(contam.length, "lap", "laps")} counted` }] : []),
    ...(melhor && tipica !== null && tipica > melhor.tempo_ms ? [{ ref: "melhor_face_tipica", en: `best lap ${segundos(tipica - melhor.tempo_ms)} quicker than the typical one` }] : []),
  ];

  const melhorCurva = curvaMelhor(curvasMedidas(voltas, limpas, parou).filter((c) => c.n >= POUCAS_VOLTAS));
  const melhorSetor = melhor && ([1, 2, 3] as const).find((k) => {
    const xs = contam.map((v) => v[`s${k}_ms`] ?? 0).filter((x) => x > 0);
    return xs.length >= 2 && melhor[`s${k}_ms`] === Math.min(...xs);
  });

  const plano: Plano = {
    corrida,
    aviso: !emCorrida || terminou === true || voltas.length === 0 ? "" : terminou === false
      ? "The race was not finished, or the app did not see it finish: say so before anything else, and ask what happened."
      : "Whether the race was finished was not recorded: never say it was.",
    resumo: emCorrida ? (aconteceu.length ? aconteceu : daCorridaToda) : foraDaCorrida.length ? foraDaCorrida : contaram,
    correuBem: [
      ...(maisRapida ? partes : []),
      ...(melhorCurva && melhorCurva.ms <= -MIN_NOTA_MS ? [{ ref: "curva_melhor", en: `T${melhorCurva.curva} is their best turn, usually ${Math.abs(melhorCurva.ms)} ms quicker than on their own ${melhorCurva.ateAli ? "reference" : "best"} lap` }] : []),
      ...(melhorSetor ? [{ ref: `setor_${melhorSetor}_na_melhor_volta`, en: `the best lap also had their best sector ${melhorSetor}` }] : []),
    ],
    sePerguntar: [...(aconteceu.length && terminou !== false ? daCorridaToda : []), ...daCorrida("setup_corrida")],
    prioridades: primeiras,
    pneus: factos.some((f) => ["pneus_lado", "pneus_fim", "pneu_quente"].includes(f.chave)),
  };
  return plano.resumo.length + plano.correuBem.length + primeiras.length > 0 ? plano : null;
}

/** Os factos que na conversa por voz têm outro nome (chamada-valores). */
const REF_NA_VOZ: Partial<Record<Facto["chave"], string>> = { curva_perde: "onde_ganhar", ritmo_stint: "ritmo_jogo_pneus" };
/** O facto que se diz a seguir a este, se houver. */
const COM_ESTE: Partial<Record<Facto["chave"], Facto["chave"][]>> = {
  combustivel_partida: ["combustivel_sobra"], bateria_vazia: ["bateria_meta"], reta_tempo: ["reta_gasta"], reta_vazia: ["reta_gasta"],
};

/** O jogo pode gerir a bateria por ele (assistência): aí não há nada que o piloto mude. */
const SE_O_JOGO_GERE = "If the game manages the battery for them (assist), leave it; if there is a next one, go to it.";
/** O que fazer na próxima vez ({nome}: o valor que lá entra). Nada disto promete tempo nem diz a causa. Da bateria: no
 *  carro de 2026 é o jogo que a gasta por si; o piloto manda no botão de potência e em levantar o pé para a
 *  carregar. */
const FAZER: Partial<Record<Facto["chave"], { nome: string; fazer: string }>> = {
  penalizacoes: { nome: "Penalties", fazer: "ask what happened; pick one place or moment where they will leave more margin." },
  voltas_anuladas: { nome: "Laps that did not count", fazer: "ask what happened there; leave a little margin at that place until every lap counts, then take it back bit by bit." },
  curva_perde: { nome: "Driving", fazer: "that turn on its own for a few laps in a row, or a programme from the list that works on it." },
  ritmo_stint: { nome: "Tyres over the run", fazer: "start the run a little calmer on the throttle out of the slow turns and compare the last laps." },
  reta_tempo: { nome: "Battery on a straight", fazer: "use the boost there again on purpose. A tow is not seen here, so say it may have helped." },
  combustivel_partida: { nome: "Fuel at the start", fazer: "start with {nome}, and put it in the decision too. It only holds for the same distance, pace and dry weather." },
  bateria_vazia: { nome: "Battery", fazer: `keep the boost for one place in the lap, or lift a little before braking on a long straight to recover, and see if it is less empty at the line. ${SE_O_JOGO_GERE}` },
  reta_vazia: { nome: "Battery", fazer: `use less boost earlier in the lap, or lift a little sooner on that straight to recover. ${SE_O_JOGO_GERE}` },
  contactos: { nome: "Contacts", fazer: "ask what happened; the game does not say whose fault they were nor on which lap." },
};
const FAZER_O_QUE_RESULTA = "the ONE thing in their favour on their quickest runs there, a few laps in a row.";
/** Conselho geral (docs/CHAMADA.md, 6.2): o que gasta os pneus de cada eixo. Não sai das medidas desta sessão. */
const POUPAR_PNEUS = "Asked how to save tyres: the rears, calmer on the throttle out of the slow turns; the fronts, less speed at the entry and less steering lock. A few laps like that in practice, and compare the wear per lap. It is general advice, not measured here: say so if asked.";

/** O bloco das notas (inglês) que a IA segue, com cada coisa escrita como `dizer` mandar ("" = não se diz) e
 *  separadas por `sep`.
 *  Os nomes "Summary", "Went well", "Priorities" e "Setup in this game" são os que as instruções dela citam
 *  (chamada-regras.ts e debrief.ts): mudar um é mudar os dois lados. */
export function notaPlano(plano: Plano, dizer: (i: Item) => string, sep: string): string {
  const ditos = (itens: Item[]) => itens.map(dizer).filter((x) => x !== "");
  const linha = (titulo: string, itens: Item[]) => { const xs = ditos(itens); return xs.length ? [`${titulo}: ${xs.join(sep)}.`] : []; };
  const ps = plano.prioridades.flatMap(({ p, itens, nome: valor }) => {
    const textos = ditos(itens);
    const { nome, fazer } = FAZER[p.facto.chave]!;
    // O que lhe resulta nessa curva só se manda fazer se se soube e se coube nos valores.
    const resulta = itens.some((i) => /^curva_\d+_ganhar$/.test(i.ref) && dizer(i) !== "");
    const aFazer = resulta ? FAZER_O_QUE_RESULTA : fazer.replace("{nome}", (valor && dizer(valor)) || "the amount in the fact");
    return textos.length ? [`${nome}: ${textos.join(`${sep}then `)}. ${p.ms === null ? "How much time it is worth was not measured: say so if asked." : "The time is measured."} Next time: ${aFazer}`] : [];
  });
  return [
    "Worked out by the app from the measurements (keep this order, never add your own):",
    ...(plano.aviso ? [plano.aviso] : []),
    ...linha("Summary", plano.resumo),
    ...linha("Went well", plano.correuBem),
    ...linha("Only if they ask", plano.sePerguntar),
    ...(ps.length
      ? ["Priorities:", ...ps.map((x, i) => `${i + 1}. ${x}`), "When all have been said: ask which one they take to the next session, naming them (never how many), or suggest a programme."]
      : ["Priorities: nothing stands out. Suggest a programme."]),
    ...(plano.pneus ? [POUPAR_PNEUS] : []),
  ].join("\n");
}

/** Onde se muda cada coisa no carro, por jogo e tipo de sessão (só o F1 25); "" se não se sabe. Repartição e
 *  diferencial ao volante: confirmado numa fonte pública (docs/CHAMADA.md, 5). Por confirmar no jogo: a asa na
 *  paragem e entre saídas, o que o parc fermé fecha (`rules/games/f1-25.yaml`), e que peça responde a cada queixa. */
export function ondeSeMuda({ jogo, tipo_sessao }: { jogo: string; tipo_sessao: string }): string {
  if (jogo !== "f1-25") return "";
  const [asa, paragem] = eCorrida({ tipo_sessao }) ? ["stop", "At the pit stop: tyres, front wing."] : ["garage", "In the garage, between runs: tyres, front wing."];
  // No contrarrelógio não há parc fermé.
  const fechado = tipo_sessao === "contra-relogio" ? "" : " With parc fermé on, all that is locked from the start of qualifying: change it in practice, before qualifying. Starting fuel: before the race.";
  return [
    "Setup in this game (if the driver says the game does not let them, believe them):",
    `- On the wheel, while driving: brake bias, on-throttle differential, energy. ${paragem} Only in the garage: rear wing, off-throttle differential, suspension, anti-roll bars, ride height, camber, toe, brake pressure, tyre pressures.${fechado}`,
    "- Rear steps out on the throttle: on-throttle differential down (wheel). Too much: slow out of the turn.",
    `- Rear loose in the middle, in the fast turns or everywhere: more rear wing (garage), or less front wing (${asa}). Too much: slow on the straights, or it stops turning.`,
    "- Rear steps out or locks on the brakes: brake bias forward (wheel). Too much: the fronts lock or it stops turning in.",
    "- Fronts lock, or it will not turn in on the brakes: brake bias to the rear (wheel). Too much: the rear gets loose on entry.",
    `- Will not turn in the middle: more front wing (${asa}), or less rear wing (garage). Too much: the rear gets loose.`,
    "- Front washes out on the throttle at the exit: on-throttle differential down (wheel). Too much: no drive.",
    "- No drive out of slow turns: on-throttle differential up (wheel). Too much: the rear spins.",
    `- Slow on the straights: less wing, one end at a time (rear: garage, front: ${asa}). Too much: it slides in the fast turns.`,
    "- Anything else: ask once in which part of the turn, entry, middle or exit. If they already said, do not ask again: say you have no change to suggest for that, and offer the setup A/B test programme.",
  ].join("\n");
}
