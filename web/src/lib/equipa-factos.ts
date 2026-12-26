/** Os factos da equipa: o que cada especialista mediu numa sessão, com o número de voltas que o
 *  sustenta. É a única fonte do cartão "A tua equipa" e do que o engenheiro recebe no debrief.
 *  Só o que está medido ou o que a app guardou: nada estimado e nenhuma causa. "Sem nada a
 *  assinalar" (há dados e nada a dizer) é diferente de "sem dados". Funções puras (node --test). */
import { mediana } from "./debrief.ts";
import { temperaturaDaSessao } from "./biblioteca.ts";
import { ESPECIALISTAS, frase, type IdEspecialista, type LinhaEquipa } from "./equipa-sessao.ts";
import { numerosOficiais } from "./mapa.ts";
import { segundosSemSinal, type Sep, tempoVolta } from "./tempos.ts";
import { SALTO_M, semSaltos } from "./travagens.ts";

export type Facto = {
  especialista: IdEspecialista;
  /** O que se mediu; é também o nome do texto no dicionário (`equipa.factos`). */
  chave: ChaveFacto;
  valores: Record<string, number | string>;
  /** Voltas medidas que o sustentam; null quando não é uma medida por volta. */
  medidas: number | null;
  /** 3 = o mais importante (serve para escolher quem fala primeiro). */
  importancia: 1 | 2 | 3;
};
export type ChaveFacto =
  | "melhor_volta" | "sem_valida" | "curva_perde" | "curva_varia_travagem" | "curva_varia_vmin" | "ritmo_stint"
  | "contactos" | "penalizacoes" | "saidas_pista" | "voltas_anuladas"
  | "desgaste" | "desgaste_sem_composto" | "combustivel" | "paragem" | "mudou_pneus" | "temp_pista"
  | "chuva_prevista" | "chuva_aviso" | "setup_mudou" | "setup_mudou_entre" | "setup_mais" | "dano_asa_frente" | "assinalou";
export type FactosEquipa = { factos: Facto[]; semNada: IdEspecialista[]; semDados: IdEspecialista[] };

export type VoltaFactos = {
  numero: number; tempo_ms: number | null; valida: boolean; s1_ms?: number | null; s3_ms?: number | null;
  corner_metrics?: { curva: number; delta_ms: number | null; travagem_m?: number | null; vmin_kmh?: number | null }[] | null;
};
export type ResumoSessao = { contactos: number; penalizacoes: number; saidas_pista: number; voltas_apagadas: number; terminou?: boolean | null };
export type ConsumoFactos = { numero: number; combustivel_kg: number | null; desgaste_pct: number | null; composto: number | null };
export type SetupFactos = { numero: number; setup: unknown };
/** O que se lê à parte. `undefined` = a leitura falhou: desse especialista não se diz nada (nem
 *  "sem dados", que não se sabe). `null` ou lista vazia = não há. */
export type LeiturasEquipa = {
  equipa: LinhaEquipa[] | null | undefined;
  resumo: ResumoSessao | null | undefined;
  consumo: ConsumoFactos[] | undefined;
  setups: SetupFactos[] | undefined;
  /** A sessão tem os extras da volta (`lap_extras`, app 0.2.3): pneus, bateria, combustível e danos
   *  estão no separador Carro do modo avançado, mesmo quando daqui não sai facto nenhum. */
  extras: boolean | undefined;
  /** Dos extras: o maior dano da asa da frente no início ou no fim de uma volta (%), e a última volta
   *  que os tem. `null`: não se sabe. */
  asaFrente?: { danoPct: number; ate: number } | null;
};
export type DadosEquipa = LeiturasEquipa & {
  jogo: string; tipo_sessao: string; condicoes: unknown; voltas: VoltaFactos[];
  /** As frases do engenheiro na língua de quem lê (lib/frases-voz). */
  frases: Record<string, string>;
};

/** Menos voltas do que isto é pouco: diz-se sempre "só N voltas medidas". */
export const POUCAS_VOLTAS = 3;
/** Com menos de 20 ms a página já mostra a curva como "igual" (tabela curva a curva). */
export const MIN_PERDA_MS = 20;
/** Tempo perdido no fim de uma volta e no início da seguinte para dizer que foi aí a paragem. */
const PERDA_PARAGEM_MS = 12_000;
/** E o que uma paragem perde de cada lado da meta (entrada e saída das boxes): um despiste perde-o
 *  só de um. */
const PERDA_DE_CADA_LADO_MS = 3_000;
/** Mais lenta do que isto face à melhor (107 %, como na consistência do estilo), uma volta tem
 *  trânsito, boxes ou um Safety Car: não mostra como o piloto conduz. */
const RITMO_LIMPO = 1.07;
/** O que tem de mudar de uma volta para a outra para se dizer que o piloto varia (`minimo`). A 20
 *  leituras por segundo, uma travagem a 300 km/h já se lê com uns 4 m de erro. `salto` (m): a partir
 *  daqui a travagem dessa volta não conta. Para a própria travagem é curto: a app só junta dois
 *  toques no travão até 60 m um do outro (`SAME_BRAKING_GAP_M` em `corners.rs`) e, numa chicane, mede
 *  ora um ora outro sem o piloto ter mudado nada. Por afinar com voltas reais. */
const VARIA = [
  { chave: "curva_varia_travagem", campo: "travagem_m", valor: "m", minimo: 10, salto: 40 },
  { chave: "curva_varia_vmin", campo: "vmin_kmh", valor: "kmh", minimo: 5, salto: SALTO_M },
] as const;
/** Pares de voltas seguidas medidas na mesma curva, e curvas assim medidas, para falar da variação. */
const MIN_PARES = 6;
const MIN_CURVAS = 4;
/** Quantas vezes mais do que a curva do meio tem de mudar a que se aponta. Quem varia o mesmo em
 *  todas não tem uma: há sempre uma à frente, por acaso, e mais ainda com poucas voltas. Simulado
 *  (3000 sessões por caso, 7 a 40 voltas limpas, 4 a 20 curvas, todas a variar o mesmo: desvio de 3 a
 *  20 m na travagem e de 2 a 8 km/h na mínima), aponta-se uma curva por acaso, contando as duas
 *  medidas, em 3 % das sessões ou menos; com voltas estranhas pelo meio (t de Student com 3 graus de
 *  liberdade) cerca de 7 %. O preço é calar mais: em 10 curvas, a que varia o quádruplo só se
 *  aponta em cerca de metade das sessões de 7 ou 8 voltas e em mais de 80 % das de 14. */
const destaca = (pares: number) => 1 + 8 / Math.sqrt(pares);
/** Voltas limpas no mesmo jogo de pneus para falar do ritmo, e quanto se tem de perder por volta. */
const MIN_STINT = 6;
const MIN_RITMO_MS = 20;
/** Os limites da tabela e do perfil de estilo (lib/estilo): fora deles não é uma medida. */
const MAX_KG = 10;
const MAX_PCT = 25;
const MAX_SETUP = 3;
/** Compostos visuais do F1 25 com nome no dicionário (`conta.estilo.compostos`). */
const COMPOSTOS = new Set([7, 8, 15, 16, 17, 18, 19, 20, 21, 22]);
const DE_CHUVA = new Set([7, 8, 15]);
/** Frases de pista que, lidas depois, não dizem nada: só valiam naquele instante ("Livre.",
 *  "Bandeira azul", a distância para o carro da frente, as voltas que o combustível ainda dava) ou
 *  são um elogio. */
const RUIDO = /^(spot\.(?!car_stopped$|slow_car$)|flag\.(green|track_clear|chequered|blue|safety_car_in|vsc_ending)$|gap\.|fuel\.laps\.|praise\.|fatigue\.in_rhythm$)/;

/** O que se diz da asa da frente, e a partir de quanto a app o diz (`WING_PCT`, car_health.rs). */
const DANO_ASA = "damage.front_wing";
const DANO_ASA_PCT = 20;

const numero = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x);
/** O 0 não é uma medida da condução: é o desgaste ou o combustível desligados no jogo. */
const medida = (x: unknown, max: number): x is number => numero(x) && x > 0 && x <= max;
const eCorrida = (d: DadosEquipa) => d.tipo_sessao === "corrida" || d.tipo_sessao === "sprint";
/** O que a app recebe de cada jogo (agent/crates/telemetry-*): só o F1 25 manda danos, previsão do
 *  tempo e pneus com nome; o LMU não manda contactos nem penalizações. Quem não podia ver nada
 *  fica "sem dados", nunca "sem nada a assinalar"; um jogo que não esteja aqui também. */
const VE: Record<string, readonly IdEspecialista[]> = {
  "f1-25": ["spotter", "diretor", "estratega", "meteorologia", "sistemas"],
  acc: ["spotter", "diretor"],
  iracing: ["spotter", "diretor"],
};
const media = (xs: number[]) => xs.reduce((a, b) => a + b, 0) / xs.length;

export function factosEquipa(dados: DadosEquipa): FactosEquipa {
  const d = { ...dados, setups: dados.setups && setupsDoPiloto(dados.setups, dados) };
  const voltas = [...d.voltas].sort((a, b) => a.numero - b.numero);
  const factos: Facto[] = [];
  const junta = (especialista: IdEspecialista, chave: ChaveFacto, valores: Facto["valores"], medidas: number | null, importancia: Facto["importancia"]) =>
    factos.push({ especialista, chave, valores, medidas, importancia });

  performance(voltas, junta);
  // Spotter e diretor: a contagem da sessão (session_summaries), que é a da licença. A do
  // diretor na app pode falhar penalizações, por isso nunca é ela que manda.
  const r = d.resumo;
  if (r && r.contactos > 0) junta("spotter", "contactos", { n: r.contactos }, null, 2);
  if (r && r.penalizacoes > 0) junta("diretor", "penalizacoes", { n: r.penalizacoes }, null, 3);
  if (r && r.saidas_pista > 0) junta("diretor", "saidas_pista", { n: r.saidas_pista }, null, 2);
  // Não são todas erros do piloto: a volta de saída das boxes e a do flashback também não contam.
  const anuladas = voltas.filter((v) => !v.valida).length || (r?.voltas_apagadas ?? 0);
  if (anuladas > 0) junta("diretor", "voltas_anuladas", { n: anuladas }, null, 2);
  pneusEEnergia(d, junta);
  if (eCorrida(d)) paragens(d, voltas, junta);
  // Com chuva a pista muda de volta para volta: nem a variação nem o ritmo são só do piloto.
  if (!podeTerChovido(d)) {
    const limpas = voltasLimpas(d.consumo, voltas, factos);
    variacao(d, limpas, junta);
    ritmoStint(d, limpas, junta);
  }

  const temp = temperaturaDaSessao(d.condicoes);
  if (temp !== null) junta("meteorologia", "temp_pista", { c: temp }, null, 1);
  const mexidas = mudancasSetup(d.setups ?? []);
  // Se faltam setups pelo meio, só se sabe entre que voltas foi.
  for (const m of mexidas.slice(0, MAX_SETUP)) junta("setup", m.volta - m.antes > 1 ? "setup_mudou_entre" : "setup_mudou", m, null, 2);
  if (mexidas.length > MAX_SETUP) junta("setup", "setup_mais", { n: mexidas.length - MAX_SETUP }, null, 1);

  // A asa partida que nenhuma volta mostra foi desfeita por um flashback: não se diz. Só com os
  // extras até à última volta e sem abandono, que senão pode ter-se partido depois deles.
  const asa = d.asaFrente;
  const asaInteira = !!asa && asa.danoPct < DANO_ASA_PCT && asa.ate >= (voltas.at(-1)?.numero ?? 0) && r?.terminou !== false;
  const calada = (p: string) => RUIDO.test(p) || (p === DANO_ASA && asaInteira);
  // O que a app guardou de cada um: a frase mais importante, ou a última se não há mais nada.
  for (const l of d.equipa ?? []) {
    const chuva = l.id === "meteorologia" ? minutosDeChuva(l) : null;
    if (chuva !== null) {
      junta("meteorologia", choveu(d, l) ? "chuva_aviso" : "chuva_prevista", { min: chuva }, null, 2);
      continue;
    }
    const temFactos = factos.some((f) => f.especialista === l.id);
    const ids = [l.importante, temFactos ? [] : l.ultima].find((x) => x.length > 0 && !x.every(calada));
    if (!ids) continue;
    if (ids.length === 1 && ids[0] === DANO_ASA) {
      junta(l.id, "dano_asa_frente", {}, null, 3);
      continue;
    }
    const texto = frase(ids, d.frases);
    if (texto) junta(l.id, "assinalou", { frase: texto.replace(/\.$/, "") }, null, 2);
  }

  // Quem não disse nada: ou tinha dados e não havia nada a dizer, ou não há dados.
  const semNada: IdEspecialista[] = [];
  const semDados: IdEspecialista[] = [];
  for (const id of ESPECIALISTAS) {
    if (factos.some((f) => f.especialista === id)) continue;
    const estado = semFactos(id, d);
    if (estado === "nada") semNada.push(id);
    else if (estado === "dados") semDados.push(id);
  }
  const ordem = (f: Facto) => ESPECIALISTAS.indexOf(f.especialista);
  return { factos: factos.sort((a, b) => ordem(a) - ordem(b)), semNada, semDados };
}

type Junta = (e: IdEspecialista, c: ChaveFacto, v: Facto["valores"], medidas: number | null, i: Facto["importancia"]) => void;

/** Um especialista sem factos: "nada" (viu e não há o que dizer), "dados" (não há dados) ou
 *  null (não se conseguiu ler: não se afirma nenhuma das duas). */
function semFactos(id: IdEspecialista, d: DadosEquipa): "nada" | "dados" | null {
  // Sem dados é certo quando o jogo não os manda; senão, sem leitura não se afirma nada.
  const nada = VE[d.jogo]?.includes(id) ? "nada" : "dados";
  // Com os extras da volta há dados do carro guardados: "sem dados" seria mentira (e sem os
  // conseguir ler, não se afirma).
  const semCarro = d.extras === false ? "dados" : null;
  switch (id) {
    case "performance":
      return d.voltas.some((v) => (v.corner_metrics ?? []).length > 0) ? null : "dados";
    case "spotter":
    case "diretor":
      return d.resumo === undefined ? null : d.resumo ? nada : "dados";
    case "pneus":
      // Medidas de vários pneus sem nome: há dados, mas não uma média que se possa dizer.
      return d.consumo === undefined || desgastes(d).size > 0 ? null : semCarro;
    case "energia":
      return d.consumo === undefined ? null : semCarro;
    case "setup":
      // Com o setup de uma só volta não se sabe se mudou.
      return d.setups === undefined ? null : setupsLidos(d.setups).length > 1 ? "nada" : "dados";
    case "estratega":
      // Em corrida, não ver uma troca não prova que não houve paragem (o mesmo composto não se
      // distingue, e há voltas por medir).
      if (eCorrida(d)) return d.consumo === undefined ? null : semCarro;
      break;
  }
  // Na equipa que a app guarda só vem quem observou alguma coisa: quem observou e ficou sem
  // frase não está "sem nada", está sem dados guardados.
  const estado = d.equipa === undefined ? null : d.equipa && !d.equipa.some((l) => l.id === id) ? nada : "dados";
  return id === "sistemas" && estado === "dados" ? semCarro : estado;
}

function performance(voltas: VoltaFactos[], junta: Junta) {
  const comTempo = voltas.filter((v) => v.valida && numero(v.tempo_ms) && v.tempo_ms > 0);
  if (comTempo.length > 0) {
    // Empate: a primeira a fazer o tempo, como na página.
    const m = comTempo.reduce((a, v) => (v.tempo_ms! < a.tempo_ms! ? v : a));
    junta("performance", "melhor_volta", { volta: m.numero, ms: m.tempo_ms! }, comTempo.length, 3);
  } else {
    const n = voltas.filter((v) => numero(v.tempo_ms) && v.tempo_ms > 0).length;
    if (n > 0) junta("performance", "sem_valida", { n }, null, 3);
  }
  // A curva com a maior perda mediana nas voltas válidas (a mesma conta do debrief).
  const porCurva = new Map<number, number[]>();
  for (const m of voltas.filter((v) => v.valida).flatMap((v) => v.corner_metrics ?? [])) {
    if (numero(m.delta_ms)) porCurva.set(m.curva, [...(porCurva.get(m.curva) ?? []), m.delta_ms]);
  }
  const pior = [...porCurva]
    .filter(([, ds]) => ds.length >= POUCAS_VOLTAS)
    .map(([curva, ds]) => ({ curva, ms: mediana(ds)!, n: ds.length }))
    .sort((a, b) => b.ms - a.ms || a.curva - b.curva)[0];
  if (pior && pior.ms >= MIN_PERDA_MS) junta("performance", "curva_perde", { curva: pior.curva, ms: pior.ms }, pior.n, 3);
}

/** As voltas em que se sabe que o piloto passou pelas boxes para trocar de pneus. */
export const naParagem = (factos: Facto[]) => (n: number) => factos.some(({ chave, valores: { de, ate } }) =>
  chave === "paragem" ? n === de || n === ate : chave === "mudou_pneus" && n > Number(de) && n < Number(ate));

const temTempo = (v: VoltaFactos) => numero(v.tempo_ms) && v.tempo_ms > 0;
/** Até este tempo, uma volta é a ritmo normal. */
export const limiteDeRitmo = (voltas: VoltaFactos[]) =>
  Math.min(...voltas.filter((v) => v.valida && temTempo(v)).map((v) => v.tempo_ms!)) * RITMO_LIMPO;
/** As voltas com consumo medido: a app só o guarda nas que não têm boxes nem flashbacks. */
export const comConsumo = (consumo: ConsumoFactos[] | undefined) =>
  new Set((consumo ?? []).filter((c) => c.combustivel_kg !== null || c.desgaste_pct !== null).map((c) => c.numero));

/** As voltas que mostram como o piloto conduz: válidas, a ritmo normal, sem a primeira da sessão
 *  (arranque ou saída das boxes) nem as da paragem. Sem tempo oficial, só conta a que tem consumo
 *  medido. `voltas` vem por ordem. */
export function voltasLimpas<V extends VoltaFactos>(consumo: ConsumoFactos[] | undefined, voltas: V[], factos: Facto[]): V[] {
  const limite = limiteDeRitmo(voltas);
  const medidas = comConsumo(consumo);
  const parou = naParagem(factos);
  return voltas.slice(1).filter((v) => v.valida && !parou(v.numero) && (temTempo(v) ? v.tempo_ms! <= limite : medidas.has(v.numero)));
}

/** A curva onde o piloto mais variou: quanto mudou o ponto de travagem, ou a velocidade mínima, de uma
 *  volta para a seguinte (a mediana, para que uma volta estranha não mande). Só voltas seguidas:
 *  assim o combustível a descer e os pneus novos não passam por variação. A travagem só conta nas
 *  sessões com os números oficiais das curvas, que são da app 0.2.2 para cá: até à 0.2.1 bastava
 *  largar o travão um instante para ficar medida metros à frente. A versão não vem com a sessão, por
 *  isso nas outras (jogos sem esses números) não se sabe e só se fala da velocidade mínima. */
function variacao(d: DadosEquipa, limpas: VoltaFactos[], junta: Junta) {
  const porCurva = new Map<number, { volta: number; travagem_m?: number | null; vmin_kmh?: number | null }[]>();
  for (const v of limpas) {
    for (const m of v.corner_metrics ?? []) porCurva.set(m.curva, [...(porCurva.get(m.curva) ?? []), { ...m, volta: v.numero }]);
  }
  let mais: { curva: number; quanto: number; voltas: number; razao: number; o: (typeof VARIA)[number] } | null = null;
  for (const o of VARIA) {
    if (o.campo === "travagem_m" && !numerosOficiais(d.jogo, d.condicoes)) continue;
    const curvas = [...porCurva].flatMap(([curva, todas]) => {
      const boas = semSaltos(todas, o.salto);
      // Mais de um quarto das voltas com a travagem noutro sítio: esta curva não se mede bem aqui.
      if (boas.length < todas.length * 0.75) return [];
      const contam = new Set<number>();
      const difs = boas.slice(1).flatMap((b, i) => {
        const a = boas[i];
        const [x, y] = [a[o.campo], b[o.campo]];
        if (b.volta !== a.volta + 1 || !numero(x) || !numero(y)) return [];
        contam.add(a.volta).add(b.volta);
        return [Math.abs(y - x)];
      });
      return difs.length < MIN_PARES ? [] : [{ curva, quanto: Math.round(mediana(difs)!), pares: difs.length, voltas: contam.size }];
    }).sort((a, b) => b.quanto - a.quanto || a.curva - b.curva);
    if (curvas.length < MIN_CURVAS) continue;
    const [c, ...outras] = curvas;
    const razao = c.quanto / o.minimo;
    if (razao < 1 || c.quanto < destaca(c.pares) * mediana(outras.map((x) => x.quanto))!) continue;
    if (!mais || razao > mais.razao) mais = { ...c, razao, o };
  }
  if (mais) junta("performance", mais.o.chave, { curva: mais.curva, [mais.o.valor]: mais.quanto }, mais.voltas, 2);
}

/** Quanto se perde por volta ao longo de um jogo de pneus. É o ritmo que se viu, não a parte do
 *  pneu: com o combustível a descer o carro fica mais rápido (o pneu pode ter perdido mais do que se
 *  vê) e o trânsito não se conhece, por isso a frase di-lo.
 *  O mesmo jogo de pneus são voltas seguidas do mesmo composto, todas com consumo: a app não o mede
 *  nas voltas de boxes. O declive é o de Theil-Sen (uma volta com trânsito não manda) e só se diz
 *  quando o limite de baixo da margem dele (95 %) ainda é metade do número: senão era do acaso. */
function ritmoStint(d: DadosEquipa, limpas: VoltaFactos[], junta: Junta) {
  const tempos = new Map(limpas.filter((v) => numero(v.tempo_ms) && v.tempo_ms > 0).map((v) => [v.numero, v.tempo_ms!]));
  const stints: { composto: number; ultima: number; voltas: { n: number; ms: number }[] }[] = [];
  for (const l of consumoMedido(d)) {
    if (!compostoConhecido(d.jogo, l.composto) || !medida(l.desgaste_pct, MAX_PCT) || !medida(l.combustivel_kg, MAX_KG)) continue;
    let s = stints[stints.length - 1];
    if (!s || s.composto !== l.composto || s.ultima !== l.numero - 1) stints.push((s = { composto: l.composto, ultima: l.numero, voltas: [] }));
    s.ultima = l.numero;
    const ms = tempos.get(l.numero);
    if (ms !== undefined) s.voltas.push({ n: l.numero, ms });
  }
  // O jogo de pneus com mais voltas limpas (empate: o primeiro).
  const s = stints.reduce<(typeof stints)[number] | null>((a, b) => (a && a.voltas.length >= b.voltas.length ? a : b), null);
  const n = s?.voltas.length ?? 0;
  if (!s || n < MIN_STINT) return;
  const porVolta = s.voltas.flatMap((b, i) => s.voltas.slice(0, i).map((a) => (b.ms - a.ms) / (b.n - a.n))).sort((a, b) => a - b);
  const ms = Math.round(mediana(porVolta)!);
  const margem = 1.96 * Math.sqrt((n * (n - 1) * (2 * n + 5)) / 18);
  const pelosMenos = porVolta[Math.floor((porVolta.length - margem) / 2) - 1] ?? 0;
  if (ms < MIN_RITMO_MS || pelosMenos < ms / 2) return;
  junta("pneus", "ritmo_stint", { composto: s.composto, de: s.voltas[0].n, ate: s.voltas[n - 1].n, ms }, n, 2);
}

export const compostoConhecido = (jogo: string, c: number | null): c is number => jogo === "f1-25" && c !== null && COMPOSTOS.has(c);

/** O consumo que diz alguma coisa da condução: no contrarrelógio o jogo não gasta nada. */
const consumoMedido = (d: DadosEquipa) =>
  d.tipo_sessao === "contra-relogio" ? [] : [...(d.consumo ?? [])].sort((a, b) => a.numero - b.numero);

/** O desgaste medido, por composto (null = o jogo não o disse). */
function desgastes(d: DadosEquipa): Map<number | null, number[]> {
  const grupos = new Map<number | null, number[]>();
  for (const l of consumoMedido(d)) {
    if (medida(l.desgaste_pct, MAX_PCT)) grupos.set(l.composto, [...(grupos.get(l.composto) ?? []), l.desgaste_pct]);
  }
  return grupos;
}

function pneusEEnergia(d: DadosEquipa, junta: Junta) {
  const grupos = desgastes(d);
  const semNome = [...grupos.keys()].filter((c) => !compostoConhecido(d.jogo, c)).length;
  for (const [c, xs] of grupos) {
    if (compostoConhecido(d.jogo, c)) junta("pneus", "desgaste", { composto: c, pct: media(xs) }, xs.length, 2);
    // Vários pneus sem nome: nem se misturam numa média nem se dizem sem se saber qual é qual.
    else if (semNome === 1) junta("pneus", "desgaste_sem_composto", { pct: media(xs) }, xs.length, 2);
  }
  const kg = consumoMedido(d).map((l) => l.combustivel_kg).filter((x) => medida(x, MAX_KG));
  if (kg.length > 0) junta("energia", "combustivel", { kg: media(kg) }, kg.length, 2);
}

/** Trocas de composto em corrida: entre a última volta medida com um e a primeira com o outro.
 *  Se nesse intervalo só um par de voltas perdeu o tempo de uma paragem (fim de uma e início da
 *  outra), foi aí, desde que se tenham visto todos os pares ou que esse tenha perdido dos dois
 *  lados da meta: senão podia ser um despiste, com a paragem numa volta sem setores. Uma troca
 *  para o mesmo composto não se vê, e por isso nunca se diz "sem paragens". */
function paragens(d: DadosEquipa, voltas: VoltaFactos[], junta: Junta) {
  const linhas = [...(d.consumo ?? [])].filter((l) => compostoConhecido(d.jogo, l.composto)).sort((a, b) => a.numero - b.numero);
  const setor = (k: "s1_ms" | "s3_ms") => mediana(voltas.filter((v) => v.valida).map((v) => v[k]).filter(numero));
  const [m1, m3] = [setor("s1_ms"), setor("s3_ms")];
  const porNumero = new Map(voltas.map((v) => [v.numero, v]));
  for (let i = 1; i < linhas.length; i++) {
    const [a, b] = [linhas[i - 1], linhas[i]];
    if (a.composto === b.composto) continue;
    const pares: { n: number; doisLados: boolean }[] = [];
    let todos = m1 !== null && m3 !== null;
    for (let n = a.numero; n < b.numero; n++) {
      const [s3, s1] = [porNumero.get(n)?.s3_ms, porNumero.get(n + 1)?.s1_ms];
      if (m1 === null || m3 === null || !numero(s3) || !numero(s1)) {
        todos = false;
        continue;
      }
      const [fim, inicio] = [s3 - m3, s1 - m1];
      if (fim + inicio >= PERDA_PARAGEM_MS) pares.push({ n, doisLados: Math.min(fim, inicio) >= PERDA_DE_CADA_LADO_MS });
    }
    const certo = pares.length === 1 && (todos || pares[0].doisLados) ? pares[0].n : null;
    junta("estratega", certo === null ? "mudou_pneus" : "paragem", {
      de: certo ?? a.numero, ate: certo === null ? b.numero : certo + 1, a: a.composto!, b: b.composto!,
    }, null, 3);
  }
}

const minutosDeChuva = (l: LinhaEquipa): number | null => {
  for (const ids of [l.importante, l.ultima]) {
    const m = ids.length === 1 ? /^rain\.in\.(\d{1,2})$/.exec(ids[0]) : null;
    if (m) return Number(m[1]);
  }
  return null;
};
/** Há sinal de que choveu: pneus de chuva, a condição da sessão ou uma frase da própria app. */
const choveu = (d: DadosEquipa, l: LinhaEquipa | undefined) =>
  d.consumo === undefined
  || (d.jogo === "f1-25" && d.consumo.some((c) => c.composto !== null && DE_CHUVA.has(c.composto)))
  || /chuva/.test(JSON.stringify(d.condicoes ?? null))
  || [...(l?.ultima ?? []), ...(l?.importante ?? [])].some((p) => p.startsWith("rain.") && !p.startsWith("rain.in."));

/** Pode ter chovido: houve sinal disso ou não se sabe. A meteorologia da app só fala de chuva e grava
 *  uma frase ou duas: com qualquer uma, mesmo só uma previsão (que pode ter tapado um "Começa a
 *  chover."), já não se dá a pista por seca. Sem a equipa gravada também não. */
const podeTerChovido = (d: DadosEquipa) => !d.equipa || d.equipa.some((l) => l.id === "meteorologia") || choveu(d, undefined);

/** O que nenhum F1 muda durante a corrida, nem na paragem (a asa da frente, os pneus, a repartição da
 *  travagem e o diferencial mudam). */
const FIXO_EM_CORRIDA = /^(asa_tras|lastro|camber_|convergencia_|suspensao_|barra_|altura_)/;
/** Os setups sem as voltas em que o jogo mandou outro que não o do piloto (visto numa corrida do F1 25,
 *  na volta da paragem: tudo diferente, e na volta seguinte outra vez o certo). Em corrida as peças
 *  fixas são sempre as mesmas: valem as que aparecem em mais voltas. Dar todas as voltas com setup.
 *  Em empate não se sabe quais são: nenhuma. */
export function setupsDoPiloto<T extends SetupFactos>(setups: T[], s: { jogo: string; tipo_sessao: string }): T[] {
  if (s.jogo !== "f1-25" || !(s.tipo_sessao === "corrida" || s.tipo_sessao === "sprint")) return setups;
  const grupos = new Map<string, T[]>();
  for (const x of setups) {
    const fixas = JSON.stringify(Object.entries(aplanar(x.setup)).filter(([k]) => FIXO_EM_CORRIDA.test(k)).sort());
    grupos.set(fixas, [...(grupos.get(fixas) ?? []), x]);
  }
  const [certos, outros] = [...grupos.values()].sort((a, b) => b.length - a.length);
  return certos && certos.length > (outros?.length ?? 0) ? certos : [];
}

/** Os setups com valores que se leem, por volta. */
const setupsLidos = (setups: SetupFactos[]) =>
  setups.map((s) => ({ volta: s.numero, v: aplanar(s.setup) })).filter((s) => Object.keys(s.v).length > 0).sort((a, b) => a.volta - b.volta);

/** O que mudou no setup de uma volta para a seguinte com setup, `antes` (sem o combustível, que
 *  desce sozinho). */
function mudancasSetup(setups: SetupFactos[]): { campo: string; de: number; para: number; antes: number; volta: number }[] {
  const planos = setupsLidos(setups);
  return planos.slice(1).flatMap(({ volta, v }, i) =>
    Object.keys(v).flatMap((campo) => {
      const [de, para] = [planos[i].v[campo], v[campo]];
      return campo !== "combustivel" && numero(de) && Math.abs(de - para) > 1e-4 ? [{ campo, de, para, antes: planos[i].volta, volta }] : [];
    }));
}
export function aplanar(s: unknown): Record<string, number> {
  const out: Record<string, number> = {};
  if (!s || typeof s !== "object" || Array.isArray(s)) return out;
  for (const [k, v] of Object.entries(s)) {
    if (numero(v)) out[k] = v;
    else if (v && typeof v === "object" && !Array.isArray(v)) for (const [k2, v2] of Object.entries(v)) if (numero(v2)) out[`${k}.${k2}`] = v2;
  }
  return out;
}

export type TextosFactos = {
  /** `conta.sessoes.equipa.factos`: um texto por facto; `<chave>_1` é o singular. */
  factos: Record<string, string>;
  /** `conta.estilo.compostos` (com os nomes do cartão por cima) e `biblioteca.nomesValores`. */
  compostos: Record<string, string>;
  campos: Record<string, string>;
};
export const nomeCampo = (campo: string, campos: Record<string, string>) =>
  campo.split(".").map((p) => campos[p] ?? p).join(", ");
/** Número curto, sem zeros a mais: 24.5 → "24,5", 54 → "54". */
export const curto = (x: number, sep: Sep) => String(Math.round(x * 100) / 100).replace(".", sep);

/** O facto numa frase, na língua de quem lê. */
export function fraseFacto(f: Facto, t: TextosFactos, sep: Sep): string {
  const v = f.valores;
  const n = f.medidas ?? (typeof v.n === "number" ? v.n : null);
  const medidas = f.medidas === null ? ""
    : (f.medidas === 1 ? t.factos.medidas_1 : f.medidas < POUCAS_VOLTAS ? t.factos.medidas_poucas : t.factos.medidas).replace("{n}", String(f.medidas));
  const composto = (x: unknown) => t.compostos[String(x)] ?? String(x);
  const pecas: Record<string, string> = {
    n: String(n ?? ""), medidas,
    volta: String(v.volta ?? ""), antes: String(v.antes ?? ""), curva: String(v.curva ?? ""), c: String(v.c ?? ""), min: String(v.min ?? ""), frase: String(v.frase ?? ""),
    m: String(v.m ?? ""), kmh: String(v.kmh ?? ""),
    tempo: numero(v.ms) ? tempoVolta(v.ms, sep) : "", s: numero(v.ms) ? segundosSemSinal(v.ms, sep) : "",
    pct: numero(v.pct) ? v.pct.toFixed(2).replace(".", sep) : "", kg: numero(v.kg) ? v.kg.toFixed(3).replace(".", sep) : "",
    composto: composto(v.composto), pneu: composto(v.composto).toLowerCase(), a: composto(v.a).toLowerCase(), b: composto(v.b).toLowerCase(),
    de: numero(v.de) ? curto(v.de, sep) : "", ate: String(v.ate ?? ""), para: numero(v.para) ? curto(v.para, sep) : "",
    campo: typeof v.campo === "string" ? nomeCampo(v.campo, t.campos) : "",
  };
  const modelo = (n === 1 ? t.factos[`${f.chave}_1`] : undefined) ?? t.factos[f.chave];
  return modelo.replace(/\{(\w+)\}/g, (tudo, k: string) => pecas[k] ?? tudo);
}

export const NOME_EN: Record<IdEspecialista, string> = {
  performance: "performance", spotter: "spotter", diretor: "sporting director", pneus: "tyres", energia: "fuel and energy",
  estratega: "strategist", meteorologia: "weather", setup: "setup", sistemas: "car systems",
};
const COMPOSTO_EN: Record<string, string> = {
  7: "inters", 8: "wets", 15: "wets", 16: "softs", 17: "mediums", 18: "hards", 19: "super softs", 20: "softs", 21: "mediums", 22: "hards",
};
const vezes = (n: number | string, um: string, varios: string) => `${n} ${n === 1 ? um : varios}`;

/** Os factos em texto compacto para o engenheiro (inglês, como o resto do contexto). Vazio se
 *  não há factos: sem dados da equipa, o debrief é o de sempre. */
export function factosParaModelo(e: FactosEquipa, campos: Record<string, string> = {}): string {
  if (e.factos.length === 0) return "";
  const um = (f: Facto): string => {
    const v = f.valores;
    const laps = f.medidas === null ? "" : ` (${vezes(f.medidas, "lap", "laps")} measured${f.medidas < POUCAS_VOLTAS ? ", too few to be sure" : ""})`;
    switch (f.chave) {
      case "melhor_volta": return `best valid lap ${v.volta}, ${tempoVolta(Number(v.ms))}`;
      case "sem_valida": return `${vezes(v.n, "timed lap", "timed laps")}, none valid`;
      case "curva_perde": return `most time usually lost at T${v.curva}, median +${v.ms} ms vs the reference lap${laps}`;
      case "curva_varia_travagem": return `braking (or lift) point changed most from one lap to the next at T${v.curva}, by about ${v.m} m${laps}`;
      case "curva_varia_vmin": return `minimum speed changed most from one lap to the next at T${v.curva}, by about ${v.kmh} km/h${laps}`;
      case "contactos": return `${vezes(v.n, "contact", "contacts")}`;
      case "penalizacoes": return `${vezes(v.n, "penalty", "penalties")}, reason not recorded`;
      case "saidas_pista": return `${vezes(v.n, "off-track", "off-tracks")}`;
      case "voltas_anuladas": return `${vezes(v.n, "lap", "laps")} did not count (can include out laps and flashbacks, so not always a mistake)`;
      case "desgaste": return `${COMPOSTO_EN[String(v.composto)] ?? "tyres"} wear ${Number(v.pct).toFixed(2)}% per lap on the most worn tyre${laps}`;
      case "desgaste_sem_composto": return `wear ${Number(v.pct).toFixed(2)}% per lap on the most worn tyre${laps}`;
      case "ritmo_stint": return `on one set of ${COMPOSTO_EN[String(v.composto)]}, laps ${v.de} to ${v.ate}, pace dropped about ${v.ms} ms per lap${laps}; burning fuel makes the car faster, so the tyres may have lost more than this (traffic unknown)`;
      case "combustivel": return `fuel ${Number(v.kg).toFixed(3)} kg per lap${laps}`;
      case "paragem": return `pit stop between laps ${v.de} and ${v.ate}, ${COMPOSTO_EN[String(v.a)]} to ${COMPOSTO_EN[String(v.b)]}`;
      case "mudou_pneus": return `changed from ${COMPOSTO_EN[String(v.a)]} to ${COMPOSTO_EN[String(v.b)]} somewhere between laps ${v.de} and ${v.ate}`;
      case "temp_pista": return `track ${v.c} °C`;
      case "chuva_prevista": return `rain was forecast ${v.min} min ahead; whether it came was not recorded`;
      case "chuva_aviso": return `rain was forecast ${v.min} min ahead`;
      case "setup_mudou": return `${nomeCampo(String(v.campo), campos)} ${curto(Number(v.de), ".")} to ${curto(Number(v.para), ".")} on lap ${v.volta}`;
      case "setup_mudou_entre": return `${nomeCampo(String(v.campo), campos)} ${curto(Number(v.de), ".")} to ${curto(Number(v.para), ".")} somewhere between laps ${v.antes} and ${v.volta}`;
      case "setup_mais": return `${v.n} more setup changes`;
      case "dano_asa_frente": return "front wing damage, cause and moment not recorded";
      case "assinalou": return `flagged during the session: "${v.frase}"`;
    }
  };
  const nomes = (ids: IdEspecialista[]) => ids.map((i) => NOME_EN[i]).join(", ");
  const linhas = ESPECIALISTAS.flatMap((id) => {
    const meus = e.factos.filter((f) => f.especialista === id);
    return meus.length ? [`${NOME_EN[id]}: ${meus.map(um).join("; ")}.`] : [];
  });
  return [
    "Team facts (what each specialist of the driver's team measured or recorded in this session):",
    ...linhas,
    ...(e.semNada.length ? [`Nothing to report: ${nomes(e.semNada)}.`] : []),
    ...(e.semDados.length ? [`No data recorded: ${nomes(e.semDados)}.`] : []),
  ].join("\n");
}
