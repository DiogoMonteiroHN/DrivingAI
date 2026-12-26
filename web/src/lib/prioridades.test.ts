// Todos os números são inventados: as corridas de `equipa-exemplo.ts`, mudadas em cada caso.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { SessaoDebrief, VoltaDebrief } from "./debrief.ts";
import { corridaExemplo, frases, leiturasExemplo, leiturasMonza, monza } from "./equipa-exemplo.ts";
import { type Facto, factosEquipa, type LeiturasEquipa } from "./equipa-factos.ts";
import { type DadosPlano, notaPlano, ondeSeMuda, planoSessao, prioridades, resumoCorrida } from "./prioridades.ts";

const f = (chave: Facto["chave"], valores: Facto["valores"] = {}): Facto => ({ especialista: "performance", chave, valores, medidas: 9, importancia: 2 });
const CURVA = f("curva_perde", { curva: 3, ms: 130 });
const PENALIZACOES = f("penalizacoes", { n: 1 });
const COMBUSTIVEL = f("combustivel_partida", { chega: 19, partiu: 24, aMais: 4 });
const vazia = (n: number, total = 12) => f("bateria_vazia", { n, total, voltas: "2,3" });
const NA_CORRIDA = { voltas: 14, corrida: true };
const ordem = (factos: Facto[], voltas = 14, corrida = true) => prioridades(factos, { voltas, corrida }).map((p) => p.facto.chave);

const dados = (s: Partial<SessaoDebrief> = {}, l: Partial<LeiturasEquipa> = {}): DadosPlano => {
  const [sessao, leituras] = [{ ...corridaExemplo, ...s }, { ...leiturasExemplo, ...l }];
  return { ...sessao, voltas: sessao.laps, leituras, factos: factosEquipa({ ...sessao, voltas: sessao.laps, frases: frases("pt-PT"), ...leituras }).factos };
};
const corrida = (...x: Parameters<typeof dados>) => Object.fromEntries(resumoCorrida(dados(...x)).map((c) => [c.chave, c.valores]));
/** As voltas da corrida com algumas mudadas. */
const voltas = (mudar: (v: VoltaDebrief) => Partial<VoltaDebrief>) => ({ laps: corridaExemplo.laps.map((v) => ({ ...v, ...mudar(v) })) });
const SEM_CARRO = { linhasCarro: undefined };

test("a ordem: penalizações, o que tem tempo medido, o que não tem, e os contactos no fim", () => {
  const contactos = f("contactos", { n: 5 });
  assert.deepEqual(ordem([contactos, COMBUSTIVEL, CURVA, PENALIZACOES]), ["penalizacoes", "curva_perde", "combustivel_partida"]);
  assert.deepEqual(ordem([contactos, COMBUSTIVEL]), ["combustivel_partida", "contactos"]);
  assert.deepEqual(ordem([]), []);
  assert.deepEqual(ordem([f("melhor_volta"), f("pneus_lado"), f("reta_gasta", { pct: 40 }), f("pneu_quente")]), [], "o que não se pode mudar não é prioridade");
});

test("com tempo medido, primeiro o que mais tira por volta; nos pneus conta a média do jogo", () => {
  const ritmo = (ms: number) => f("ritmo_stint", { composto: 17, de: 2, ate: 12, ms });
  // 30 ms por volta em dez voltas: em média, 150 face à primeira.
  assert.deepEqual(prioridades([CURVA, ritmo(30)], NA_CORRIDA).map((p) => [p.area, p.ms]), [["pneus", 150], ["conducao", 130]]);
  assert.deepEqual(prioridades([CURVA, ritmo(22)], NA_CORRIDA).map((p) => [p.area, p.ms]), [["conducao", 130], ["pneus", 110]]);
  // Empate: a condução, que é a primeira da lista.
  assert.deepEqual(ordem([ritmo(26), CURVA]), ["curva_perde", "ritmo_stint"]);
  assert.equal(prioridades([COMBUSTIVEL], NA_CORRIDA)[0].ms, null, "não se mediu quanto vale");
});

test("o que se mediu e é pouco vem depois do que se viu na corrida toda", () => {
  const curva = (ms: number) => f("curva_perde", { curva: 3, ms });
  assert.deepEqual(ordem([curva(99), vazia(10), COMBUSTIVEL]), ["combustivel_partida", "bateria_vazia", "curva_perde"]);
  assert.deepEqual(ordem([curva(100), vazia(10), COMBUSTIVEL]), ["curva_perde", "combustivel_partida", "bateria_vazia"]);
  assert.deepEqual(ordem([curva(30), f("contactos", { n: 5 })]), ["curva_perde", "contactos"], "os contactos ficam sempre no fim");
  // Sem mais nada, o pouco que se mediu continua a ser o que há.
  assert.deepEqual(ordem([curva(30)]), ["curva_perde"]);
});

test("combustível a mais: só a partir do que gastam duas voltas", () => {
  for (const [aMais, sim] of [[1, false], [1.9, false], [2, true]] as const) {
    assert.equal(ordem([f("combustivel_partida", { chega: 20, partiu: 24, aMais })]).length === 1, sim, String(aMais));
  }
});

test("voltas cortadas: fora da corrida, e só quando são muitas, vêm primeiro", () => {
  const cortadas = (n: number, c?: number) => f("voltas_anuladas", { n, ...(c === undefined ? {} : { cortadas: c }) });
  assert.deepEqual(ordem([CURVA, cortadas(4, 4)], 20, false), ["voltas_anuladas", "curva_perde"]);
  assert.deepEqual(ordem([CURVA, cortadas(4, 3)], 20, false), ["curva_perde"], "três em vinte é pouco");
  assert.deepEqual(ordem([CURVA, cortadas(6)], 20, false), ["curva_perde"], "não se sabe onde foram: podem ser voltas de entrada e saída");
  assert.deepEqual(ordem([CURVA, cortadas(9, 9)], 20, true), ["curva_perde"], "na corrida a volta cortada conta na mesma");
  assert.deepEqual(ordem([cortadas(9, 9), PENALIZACOES], 20, false), ["penalizacoes"], "das regras, uma só");
});

test("sem tempo medido, pela parte das voltas em que se viu; e uma só por área", () => {
  const reta = f("reta_vazia", { de: 2, ate: 3, meta: 0, n: 5, total: 8 });
  assert.deepEqual(ordem([vazia(4), reta, COMBUSTIVEL]), ["combustivel_partida", "reta_vazia"], "a bateria só uma vez");
  assert.deepEqual(ordem([vazia(10), reta]), ["bateria_vazia"]);
  assert.deepEqual(ordem([vazia(2)]), [], "duas em doze voltas é pouco");
  // Se gastar mais lá deu tempo que se sinta, é isso que se diz da bateria; se deu pouco, o que se viu vem antes.
  const deuTempo = (ms: number) => f("reta_tempo", { de: 2, ate: 3, meta: 0, ms });
  assert.deepEqual(ordem([vazia(10), deuTempo(110), CURVA]), ["curva_perde", "reta_tempo"]);
  assert.deepEqual(ordem([vazia(10), deuTempo(40), CURVA]), ["curva_perde", "bateria_vazia"]);
});

test("contactos: três ou mais e pelo menos um por cada quatro voltas", () => {
  for (const [n, total, sim] of [[2, 4, false], [3, 12, true], [3, 13, false], [6, 24, true]] as const) assert.equal(ordem([f("contactos", { n })], total).length === 1, sim, `${n} em ${total}`);
});

test("o resumo da corrida: voltas e paragem pelas boxes, incidentes, antes e depois, e o setup", () => {
  assert.deepEqual(corrida(), {
    corrida_resumo: { n: 14, p: 1, voltas: "6" }, corrida_incidentes: { contactos: 4, penalizacoes: 0 }, corrida_partes: { ms: 395 },
    setup_corrida: { fe: 31, tr: 22, rep: 54, dif: 45, mudou: 0 },
  });
  // Sem os dados do carro, a paragem vê-se pela troca de composto.
  assert.deepEqual(corrida({}, SEM_CARRO), corrida());
  // Fora da corrida não há resumo dela.
  assert.deepEqual(corrida({ tipo_sessao: "treino" }), {});
  assert.deepEqual(corrida({ laps: [] }), {});
});

test("numa corrida que não se viu acabar não se diz quantas voltas teve, e avisa-se", () => {
  const plano = (resumo: LeiturasEquipa["resumo"]) => planoSessao(dados({}, { resumo }))!;
  const feito = leiturasExemplo.resumo!;
  assert.equal(plano(feito).aviso, "");
  for (const [resumo, aviso] of [
    [{ ...feito, terminou: false }, /^The race was not finished, or the app did not see it finish: say so before anything else/],
    [{ ...feito, terminou: null }, /^Whether the race was finished was not recorded: never say it was\.$/],
    [null, /not recorded: never say it was/], [undefined, /not recorded: never say it was/],
  ] as const) {
    const p = plano(resumo as LeiturasEquipa["resumo"]);
    assert.match(p.aviso, aviso);
    assert.ok(!p.corrida.some((c) => c.chave === "corrida_resumo"));
    const nota = notaPlano(p, (i) => i.ref, ", ");
    assert.ok(nota.includes(`\n${p.aviso}\n`));
    assert.doesNotMatch(nota, /corrida_resumo/);
  }
  // Inacabada: as voltas que ficaram gravadas dizem-se, porque é por aí que se percebe onde ficou.
  assert.deepEqual(plano({ ...feito, terminou: false }).resumo.map((i) => i.ref), ["voltas", "corrida_incidentes"]);
  // Fora da corrida não há corrida que acabar.
  assert.equal(planoSessao(dados({ tipo_sessao: "treino" }, { resumo: null }))!.aviso, "");
});

test("falta a medida dos pneus numa volta: a paragem vê-se pela troca de composto", () => {
  const semRoda = (n: number) => leiturasExemplo.linhasCarro!.map((l) => (l.numero === n
    ? { ...l, carro: { ...l.carro, fim: { ...l.carro.fim!, desg: [2, null, 2, 2] } } } : l)) as LeiturasEquipa["linhasCarro"];
  assert.deepEqual(corrida({}, { linhasCarro: semRoda(10) }).corrida_resumo, { n: 14, p: 1, voltas: "6" });
  // Mas passar pelas boxes noutra volta continua a calar o número delas.
  const outra = semRoda(10)!.map((l) => (l.numero === 12 ? { ...l, carro: { ...l.carro, boxes: true } } : l));
  assert.equal(corrida({}, { linhasCarro: outra }).corrida_resumo, undefined);
});

test("sem parar só se diz com as boxes de todas as voltas", () => {
  const linhas = leiturasExemplo.linhasCarro!.map(({ numero, carro }) => ({
    numero, carro: { ...carro, boxes: false, fim: { comp: 17, idade: numero, desg: [numero, numero, numero, numero] } },
  }));
  const consumo = leiturasExemplo.consumo!.map((c) => ({ ...c, composto: 17 }));
  assert.deepEqual(corrida({}, { linhasCarro: linhas, consumo }).corrida_resumo, { n: 14, p: 0, voltas: "" });
  assert.equal(corrida({}, { linhasCarro: linhas.slice(1), consumo }).corrida_resumo, undefined);
  assert.equal(corrida({}, { ...SEM_CARRO, consumo }).corrida_resumo, undefined, "trocar para o mesmo composto não se vê");
  // Passou pelas boxes e saiu com os mesmos pneus (uma penalização, por exemplo): não se sabe o que foi.
  const passou = linhas.map((l) => ({ ...l, carro: { ...l.carro, boxes: l.numero === 4 || l.numero === 5 } }));
  assert.equal(corrida({}, { linhasCarro: passou, consumo }).corrida_resumo, undefined);
  // Acabou a corrida nas boxes.
  const acabou = linhas.map((l) => ({ ...l, carro: { ...l.carro, boxes: l.numero === 14 } }));
  assert.equal(corrida({}, { linhasCarro: acabou, consumo }).corrida_resumo, undefined);
});

test("sem os dados do carro, uma paragem que pode não se ter visto cala o número delas", () => {
  const semConsumo = (...ns: number[]) => ({ ...SEM_CARRO, consumo: leiturasExemplo.consumo!.filter((c) => !ns.includes(c.numero)) });
  // Duas voltas sem consumo (um flashback em cada), mas a ritmo normal: não foi paragem.
  assert.equal(corrida({}, semConsumo(10, 11)).corrida_resumo.p, 1);
  // As mesmas, muito mais lentas, ou sem tempo: pode ter sido.
  assert.equal(corrida(voltas((v) => (v.numero === 11 ? { tempo_ms: v.tempo_ms! + 15_000 } : {})), semConsumo(10, 11)).corrida_resumo, undefined);
  assert.equal(corrida(voltas((v) => (v.numero === 11 ? { tempo_ms: null } : {})), semConsumo(10, 11)).corrida_resumo, undefined);
  // A primeira volta já perde no arranque: não chega para se desconfiar.
  assert.equal(corrida(voltas((v) => (v.numero === 1 ? { tempo_ms: v.tempo_ms! + 9_000 } : {})), semConsumo(1, 2)).corrida_resumo.p, 1);
});

test("falta uma volta na lista: não se diz quantas fez, e o resto fica", () => {
  const r = corrida({ laps: corridaExemplo.laps.filter((v) => v.numero !== 9) });
  assert.deepEqual(Object.keys(r), ["corrida_incidentes", "setup_corrida"]);
});

test("os incidentes: só com o resumo lido e nos jogos que os mandam", () => {
  for (const resumo of [null, undefined]) assert.equal(corrida({}, { resumo }).corrida_incidentes, undefined);
  assert.equal(corrida({ jogo: "lmu" }, SEM_CARRO).corrida_incidentes, undefined);
  assert.deepEqual(corrida({ jogo: "acc" }, SEM_CARRO).corrida_incidentes, { contactos: 4, penalizacoes: 0 });
});

test("antes e depois da paragem: mais lento também se diz; com chuva, poucas voltas ou quase igual, não", () => {
  const mais = (ms: number) => voltas((v) => (v.numero > 7 ? { tempo_ms: v.tempo_ms! + ms } : {}));
  assert.deepEqual(corrida(mais(1_000)).corrida_partes, { ms: -605 });
  assert.equal(corrida(mais(350)).corrida_partes, undefined);
  assert.equal(corrida({}, { equipa: [{ id: "meteorologia", observacoes: 1, ditas: 1, ultima: ["rain.started"], importante: [] }] }).corrida_partes, undefined);
  assert.equal(corrida(voltas((v) => ({ valida: v.numero > 5 }))).corrida_partes, undefined);
});

test("setup: só com os quatro valores, e os do fim quando mexeu neles pelo caminho", () => {
  const mexeu = leiturasExemplo.setups!.map(({ numero, setup }) => ({ numero, setup: { ...(setup as object), ...(numero > 3 ? { reparticao_travoes: 56 } : {}) } }));
  assert.deepEqual(corrida({}, { setups: mexeu }).setup_corrida, { fe: 31, tr: 22, rep: 56, dif: 45, mudou: 1 });
  const sem = { ...(leiturasExemplo.setups![0].setup as Record<string, number>), asa_tras: null };
  assert.equal(corrida({}, { setups: [{ numero: 1, setup: sem }] }).setup_corrida, undefined);
  assert.equal(corrida({}, { setups: undefined }).setup_corrida, undefined);
});

test("o plano da corrida: o que se diz e por que ordem, na voz e por escrito", () => {
  const plano = planoSessao(dados())!;
  assert.deepEqual(notaPlano(plano, (i) => i.ref, ", ").split("\n").map((x) => x.split(" Next time:")[0]), [
    "Worked out by the app from the measurements (keep this order, never add your own):",
    "Summary: corrida_incidentes.",
    "Went well: corrida_partes, setor_1_na_melhor_volta.",
    "Only if they ask: corrida_resumo, setup_corrida.",
    "Priorities:",
    "1. Fuel at the start: combustivel_partida, then combustivel_sobra. How much time it is worth was not measured: say so if asked.",
    "2. Battery: bateria_vazia, then bateria_meta. How much time it is worth was not measured: say so if asked.",
    "3. Driving: onde_ganhar, then curva_2_ganhar. The time is measured.",
    "When all have been said: ask which one they take to the next session, naming them (never how many), or suggest a programme.",
    "Asked how to save tyres: the rears, calmer on the throttle out of the slow turns; the fronts, less speed at the entry and less steering lock. A few laps like that in practice, and compare the wear per lap. It is general advice, not measured here: say so if asked.",
  ]);
  // O combustível leva o nome com o número, para entrar a meio da sugestão e da decisão.
  assert.match(notaPlano(plano, (i) => i.ref, ", "), /Next time: start with combustivel_partida_nome, and put it in the decision too\./);
  assert.match(notaPlano(plano, (i) => (i.ref === "combustivel_partida_nome" ? "" : i.ref), ", "), /Next time: start with the amount in the fact, and/);
  const escrito = notaPlano(plano, (i) => i.en, "; ");
  assert.match(escrito, /^Summary: 4 contacts and no penalties\.$/m);
  assert.match(escrito, /^Only if they ask: 14 laps, 1 stop \(at the end of lap 6\); raced with front wing 31, rear wing 22/m);
  assert.match(escrito, /^Went well: typical lap after the stop 0\.4 s quicker than before it, on fresher tyres and with less fuel; the best lap also/m);
  assert.match(escrito, /Next time: start with 19 kg, and put it in the decision too/);
  assert.match(escrito, /through T2: minimum speed 3 km\/h higher, full throttle 7 m earlier \(it goes together with being quicker there, not proven to be the cause\)/);
  assert.match(escrito, /19 kg of fuel at the start would have been enough instead of 24/);
  assert.doesNotMatch(escrito, /undefined|NaN|null|\{|corrida_|bateria_/);
});

test("mais lento depois da paragem não é coisa que correu bem: vai no resumo", () => {
  const nota = notaPlano(planoSessao(dados(voltas((v) => (v.numero > 7 ? { tempo_ms: v.tempo_ms! + 1_000 } : {}))))!, (i) => i.ref, ", ");
  assert.match(nota, /^Summary: corrida_incidentes, corrida_partes\.$/m);
  assert.doesNotMatch(nota, /Went well: [^\n]*corrida_partes/);
});

test("o que não coube nos valores não se cita", () => {
  const plano = planoSessao(dados())!;
  const nota = notaPlano(plano, (i) => (/^(voltas|onde_ganhar)$/.test(i.ref) ? i.ref : ""), ", ");
  assert.doesNotMatch(nota, /Summary|Went well|Only if they ask|\b2\./);
  // Sem o que lhe resulta nessa curva, não se manda fazer "a coisa desse facto".
  assert.match(nota, /1\. Driving: onde_ganhar\. The time is measured\. Next time: that turn on its own/);
});

test("sessões antigas, outros jogos e treinos: o plano com o que houver, e nenhum sem nada", () => {
  const nua = (s: Partial<SessaoDebrief>) => planoSessao({ ...dados(s, { equipa: null, resumo: null, consumo: [], setups: [], extras: false, linhasCarro: undefined }) });
  const antiga = nua({ laps: corridaExemplo.laps.slice(0, 2).map((v) => ({ ...v, corner_metrics: null })) })!;
  assert.deepEqual([antiga.corrida, antiga.resumo.map((i) => i.ref), antiga.prioridades], [[], ["voltas"], []]);
  assert.match(notaPlano(antiga, (i) => i.ref, ", "), /\nPriorities: nothing stands out\. Suggest a programme\.$/);
  assert.doesNotMatch(notaPlano(antiga, (i) => i.ref, ", "), /Asked how to save tyres/, "sem pneus medidos não há conselho deles");
  const treino = nua({ jogo: "iracing", tipo_sessao: "treino" })!;
  assert.deepEqual([treino.corrida, treino.resumo.map((i) => i.ref), treino.prioridades.map((p) => p.p.facto.chave)], [[], ["voltas_validas", "melhor_face_tipica"], ["curva_perde"]]);
  assert.equal(nua({ laps: [] }), null);
  assert.equal(nua({ laps: [], tipo_sessao: "treino" }), null);
  // Monza não tem dados do carro e tem duas penalizações, que vêm primeiro.
  const m = planoSessao({ ...monza, voltas: monza.laps, leituras: leiturasMonza, factos: factosEquipa({ ...monza, voltas: monza.laps, frases: frases("pt-PT"), ...leiturasMonza }).factos })!;
  assert.deepEqual(m.prioridades.map((p) => p.p.facto.chave), ["penalizacoes", "curva_perde", "contactos"]);
});

/** Um treino inventado: voltas a ritmo normal, cada uma melhor num setor diferente (múltiplos de 8, para os
 *  microssetores somarem a volta). */
const treino = (mudar: (v: VoltaDebrief) => Partial<VoltaDebrief> = () => ({})) => {
  const laps = corridaExemplo.laps.slice(1, 6).map((v, i) => {
    const [s1, s2, s3] = [30_000 + (i === 0 ? 0 : 320), 31_000 + (i === 1 ? 0 : 200), 29_600 + (i === 2 ? 0 : 160)];
    const micro = Array.from({ length: 24 }, (_, k) => [s1, s2, s3][Math.floor(k / 8)] / 8);
    return { ...v, tempo_ms: s1 + s2 + s3, s1_ms: s1, s2_ms: s2, s3_ms: s3, microsetores_ms: micro };
  }).map((v) => ({ ...v, ...mudar(v) }));
  const base = dados({ laps, tipo_sessao: "treino" }, { resumo: null, linhasCarro: undefined, setups: [] });
  return planoSessao(base)!;
};

test("num treino conta-se a volta ideal e as voltas cortadas, e não as que contaram", () => {
  const limpo = treino();
  assert.deepEqual(limpo.resumo.map((i) => i.ref), ["ideal_face_melhor"]);
  assert.match(limpo.resumo[0].en, /^ideal lap \(the best bits of different laps, a ceiling\) 0\.\d s quicker than the best one$/);
  // Duas das cinco cortadas na curva 3 e uma na 1: primeiro as do sítio onde foi mais vezes.
  const m: Record<number, number> = { 2: 800, 4: 3400, 5: 3420 };
  const comCortes = treino((v) => (m[v.numero] ? { valida: false, anulada_m: m[v.numero] } : {}));
  const [regras] = comCortes.prioridades;
  assert.equal(regras.p.facto.chave, "voltas_anuladas");
  assert.deepEqual(regras.itens.map((i) => i.ref), ["voltas_anuladas", "volta_4_anulada", "volta_5_anulada"]);
  assert.equal(regras.itens[1].en, "lap 4 was invalidated around T3");
  assert.ok(!comCortes.resumo.some((i) => i.ref === "voltas_anuladas"), "não se diz duas vezes");
  assert.match(notaPlano(comCortes, (i) => i.ref, ", "), /1\. Laps that did not count: voltas_anuladas, then volta_4_anulada, then volta_5_anulada\. [^\n]*leave a little margin at that place/);
  // Uma volta anulada sem se saber onde: diz-se quantas, mas não é prioridade.
  const semOnde = treino((v) => (v.numero === 4 ? { valida: false } : {}));
  assert.ok(semOnde.resumo.some((i) => i.ref === "voltas_anuladas"));
  assert.ok(!semOnde.prioridades.some((p) => p.p.facto.chave === "voltas_anuladas"));
});

test("a volta ideal quase igual à melhor não é assunto", () => {
  // Na corrida inventada, posta como treino, a ideal só ganha dez milésimos.
  assert.deepEqual(planoSessao(dados({ tipo_sessao: "treino" }))!.resumo.map((i) => i.ref), ["voltas_validas", "melhor_face_tipica"]);
});

test("a condução leva o setor, se valer mais do que a curva", () => {
  const conducao = (p: ReturnType<typeof treino>) => p.prioridades.find((x) => x.p.area === "conducao")!;
  const curvas = (ms: number) => (v: VoltaDebrief) => ({ corner_metrics: v.corner_metrics!.map((c) => ({ ...c, delta_ms: c.curva === 2 && v.numero !== 2 ? ms : 0 })) });
  // A melhor volta (a 2) perdeu 200 ms no setor 2 para o melhor dele.
  assert.deepEqual(conducao(treino(curvas(60))).itens.map((i) => i.ref).filter((r) => !/_ganhar$/.test(r) || r === "onde_ganhar" || r === "setor_a_ganhar"), ["onde_ganhar", "setor_a_ganhar"]);
  assert.match(conducao(treino(curvas(60))).itens.at(-1)!.en, /^on the best lap, sector 2 was 0\.2 s slower than their own best sector 2$/);
  assert.ok(!conducao(treino(curvas(400))).itens.some((i) => i.ref === "setor_a_ganhar"));
});

test("onde se muda o setup só se diz no F1 25, conforme a sessão, e nunca com um valor", () => {
  assert.equal(ondeSeMuda({ jogo: "iracing", tipo_sessao: "corrida" }), "");
  const em = (tipo_sessao: string) => ondeSeMuda({ jogo: "f1-25", tipo_sessao });
  for (const tipo of ["treino", "qualificacao", "sprint", "corrida", "contra-relogio"]) {
    const t = em(tipo);
    assert.match(t, /^Setup in this game \(if the driver says the game does not let them, believe them\):/);
    assert.doesNotMatch(t, /\d/);
    assert.ok(t.length < 2_100, `${tipo}: ${t.length}`);
    // Todas as queixas têm resposta, e a que não tem não se pergunta outra vez.
    for (const queixa of [/Rear loose in the middle, in the fast turns or everywhere/, /Front washes out on the throttle at the exit/, /Slow on the straights/, /do not ask again: [^\n]*setup A\/B test programme/]) assert.match(t, queixa, tipo);
    // Só na corrida há paragem.
    assert.equal(/pit stop|\(stop\)|front: stop/.test(t), tipo === "corrida" || tipo === "sprint", tipo);
    assert.equal(/parc fermé/.test(t), tipo !== "contra-relogio", tipo);
  }
  assert.match(em("qualificacao"), /In the garage, between runs: tyres, front wing\./);
});
