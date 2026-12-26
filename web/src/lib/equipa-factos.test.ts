import assert from "node:assert/strict";
import { test } from "node:test";
import { REGISTO_LINGUAS } from "../i18n/linguas.ts";
import { corridaExemplo, dicionario, frases, leiturasExemplo, leiturasMonza, monza } from "./equipa-exemplo.ts";
import { type ChaveFacto, type DadosEquipa, type Facto, factosEquipa, factosParaModelo, fraseFacto, setupsDoPiloto } from "./equipa-factos.ts";
import { doCarro } from "./carro-factos.ts";
import { ESPECIALISTAS, type IdEspecialista, type LinhaEquipa } from "./equipa-sessao.ts";

const pt = frases("pt-PT");
const base: DadosEquipa = { ...monza, voltas: monza.laps, frases: pt, ...leiturasMonza };
/** Uma sessão sem nada: nem voltas, nem resumo, nem equipa. */
const vazia: DadosEquipa = {
  jogo: "f1-25", tipo_sessao: "treino", condicoes: null, voltas: [], frases: pt, equipa: null, resumo: null, consumo: [], setups: [], extras: false,
};
const textos = (l = "pt") => {
  const d = dicionario(l);
  return { factos: d.conta.sessoes.equipa.factos, compostos: { ...d.conta.estilo.compostos, ...d.conta.sessoes.equipa.compostos }, campos: d.biblioteca.nomesValores, lingua: REGISTO_LINGUAS.find((x) => x.caminho === l)!.codigo };
};
const de = (d: DadosEquipa, id: IdEspecialista, l = "pt", sep: "," | "." = ",") =>
  factosEquipa(d).factos.filter((f) => f.especialista === id).map((f) => fraseFacto(f, textos(l), sep)).join(" ").replaceAll("\u00a0", " ");
const estado = (d: DadosEquipa, id: IdEspecialista) => {
  const e = factosEquipa(d);
  return e.factos.some((f) => f.especialista === id) ? "factos" : e.semNada.includes(id) ? "nada" : e.semDados.includes(id) ? "dados" : null;
};
const linha = (id: IdEspecialista, o: Partial<LinhaEquipa> = {}): LinhaEquipa => ({ id, observacoes: 3, ditas: 1, ultima: [], importante: [], ...o });
const volta = (numero: number, tempo_ms: number | null, valida = true) => ({ numero, tempo_ms, valida });

test("Monza: cada especialista diz o que foi medido", () => {
  const esperado: Record<IdEspecialista, string> = {
    performance: "Melhor volta: a 13, em 1:24,000 (entre 11 voltas válidas com tempo). A curva 1 é onde costumas perder mais tempo: 0,170 s por volta face à tua melhor volta (9 voltas medidas).",
    spotter: "4 contactos. Assinalou: “Bandeira amarela no setor um”.",
    diretor: "2 penalizações; o motivo não ficou gravado. 1 saída de pista.",
    pneus: "Médios: 3,25% de desgaste por volta no pneu mais gasto (só 2 voltas medidas). Macios: 5,50% de desgaste por volta no pneu mais gasto (só 2 voltas medidas).",
    energia: "1,345 kg de combustível por volta (8 voltas medidas).",
    estratega: "Paragem entre as voltas 10 e 11: de médios para macios.",
    meteorologia: "Pista a 35 °C. Chuva prevista a 10 min; não ficou gravado se chegou.",
    setup: "Repartição da travagem: de 55 para 56 na volta 2. Diferencial a acelerar: de 60 para 58 na volta 5. Asa da frente: de 4 para 5 na volta 11.",
    sistemas: "Dano na asa da frente.",
  };
  for (const id of ESPECIALISTAS) assert.equal(de(base, id), esperado[id], id);
  const e = factosEquipa(base);
  assert.deepEqual([e.semNada, e.semDados], [[], []]);
});

/** A corrida inventada com os dados do carro. */
const comCarro: DadosEquipa = { ...corridaExemplo, voltas: corridaExemplo.laps, frases: pt, ...leiturasExemplo };

test("os dados do carro: cada especialista diz também o que o carro mediu", () => {
  assert.equal(de(comCarro, "energia"), "1,200 kg de combustível por volta (11 voltas medidas). Acabaste com 6,8 kg de combustível, que davam para mais 5 voltas. "
    + "Para uma corrida igual chegavam 19 kg à partida em vez de 24, com uma volta de margem. Numa volta típica gastas 5,2 MJ de bateria e recuperas 5. "
    + "Passaste na meta com a bateria quase vazia nas voltas 2, 3, 5 e 9. Numa volta típica passas na meta com a bateria a 39% do máximo que lá teve. "
    + "Acabaste a corrida com a bateria a 24% do máximo que teve na meta.");
  assert.ok(de(comCarro, "pneus").endsWith("Na paragem, o pneu mais gasto era o de trás à esquerda, com 14% de desgaste em 6 voltas. "
    + "No fim, o pneu mais gasto era o de trás à esquerda, com 19% de desgaste em 8 voltas. Os pneus da esquerda gastaram-se mais, 2,2% por volta contra 1,6% do outro lado. "
    + "O pneu de trás à esquerda foi quase sempre o que mais aqueceu, 101 °C numa volta típica."));
  assert.equal(de(comCarro, "sistemas"), "O travão da frente à esquerda aqueceu quase sempre mais do que o do outro lado, uns 80 °C.");
  // Sem eles (sessão antiga, ou o piloto ainda não aceitou que vão para a IA), fica tudo como antes; o consumo sai do
  // que ficou guardado à parte.
  const { factos } = factosEquipa({ ...comCarro, linhasCarro: undefined });
  const semConsumo = (fs: Facto[]) => fs.filter((f) => !doCarro(f) && !["desgaste", "combustivel"].includes(f.chave));
  assert.deepEqual(semConsumo(factosEquipa(comCarro).factos), semConsumo(factos));
  assert.equal(factos.find((f) => f.chave === "combustivel")!.medidas, leiturasExemplo.consumo!.length);
  assert.equal(factos.some(doCarro), false);
});

test("o consumo sai das linhas do carro, que têm todas as voltas; o guardado à parte só vale onde elas não chegam", () => {
  const facto = (chave: string, mais: Partial<DadosEquipa> = {}) => factosEquipa({ ...comCarro, ...mais }).factos.filter((f) => f.chave === chave).map((f) => [f.valores, f.medidas]);
  // O consumo guardado tem metade das voltas, e outros números: não manda.
  const consumo = leiturasExemplo.consumo!.filter((c) => c.numero % 2).map((c) => ({ ...c, combustivel_kg: 1.9, desgaste_pct: 9 }));
  assert.deepEqual(facto("combustivel", { consumo }).map(([v, n]) => [Number((v as { kg: number }).kg).toFixed(3), n]), [["1.200", 11]]);
  // 2,4 é o da roda de trás à esquerda, a mais gasta: não o de outra roda (o jogo e o ecrã têm ordens diferentes).
  assert.deepEqual(facto("desgaste", { consumo }).map(([v, n]) => [(v as { composto: number }).composto, Number((v as { pct: number }).pct).toFixed(2), n]), [[17, "2.40", 4], [18, "2.40", 7]]);
  // Só com uma linha, e três voltas guardadas: valem as guardadas.
  const uma = leiturasExemplo.linhasCarro!.filter((l) => l.numero === 3);
  assert.deepEqual(facto("combustivel", { consumo, linhasCarro: uma }).map(([v]) => Number((v as { kg: number }).kg).toFixed(1)), ["1.9"]);
  // Sem nada guardado, contam as que houver.
  assert.deepEqual(facto("combustivel", { consumo: [], linhasCarro: uma }).map(([, n]) => n), [1]);
});

test("a bateria vazia no fim da reta em todas as voltas que se viram diz-se assim, e não 'em 7 das 7'", () => {
  const dito = (n: number, lingua = "pt") => fraseFacto({ especialista: "energia", chave: "reta_vazia", valores: { de: 2, ate: 3, meta: 0, n, total: 7 }, medidas: 7, importancia: 3 }, textos(lingua), lingua === "en" ? "." : ",");
  assert.match(dito(7), /em todas as 7\u00a0voltas que vimos\.$/);
  assert.match(dito(5), /em 5 das 7\u00a0voltas que vimos\.$/);
  for (const l of ["br", "es", "en"]) assert.doesNotMatch(dito(7, l), /7 [^.]* 7/, l);
});

test("as voltas que o jogo cortou a meio contam-se à parte das que já começaram anuladas", () => {
  const com = (ms: (number | null | undefined)[]) => factosEquipa({ ...vazia, voltas: ms.map((anulada_m, i) => ({ ...volta(i + 1, 80_000, false), anulada_m })) }).factos.find((f) => f.chave === "voltas_anuladas")!.valores;
  assert.deepEqual(com([0, 900, 2400, null, undefined]), { n: 5, cortadas: 2 });
  assert.deepEqual(com([0, null]), { n: 2 });
});

test("os dados do carro: chuva, contrarrelógio, corrida inacabada e a volta que um flashback desfez", () => {
  const chaves = (mais: Partial<DadosEquipa>) => factosEquipa({ ...comCarro, ...mais }).factos.filter(doCarro).map((f) => f.chave);
  const retas = (["reta_gasta", "reta_tempo"] as const).map((chave): Facto => ({ especialista: "energia", chave, valores: { de: 2, ate: 3, meta: 0, pct: 40, ms: 60 }, medidas: 7, importancia: 2 }));
  const todas = chaves({ retas });
  const choveu = [linha("meteorologia", { ultima: ["rain.started"] })];
  assert.deepEqual(chaves({ retas, equipa: choveu }), todas.filter((c) => c !== "combustivel_partida" && c !== "reta_tempo"));
  assert.deepEqual(chaves({ retas, tipo_sessao: "contra-relogio" }), []);
  assert.deepEqual(chaves({ retas, resumo: { ...leiturasExemplo.resumo!, terminou: false } }), todas.filter((c) => !/^combustivel_|_fim$/.test(c)));
  // A linha de uma volta 15 que já não existe: a última é a 14 na mesma.
  const [ultima] = leiturasExemplo.linhasCarro!.slice(-1);
  assert.deepEqual(chaves({ retas, linhasCarro: [...leiturasExemplo.linhasCarro!, { ...ultima, numero: 15 }] }), todas);
  assert.deepEqual(chaves({ retas, linhasCarro: [] }), [], "sem linhas, nem as retas");
});

test("sessão sem nada: todos sem dados, nenhum facto e nada para o modelo", () => {
  const e = factosEquipa(vazia);
  assert.deepEqual(e, { factos: [], semNada: [], semDados: [...ESPECIALISTAS] });
  assert.equal(factosParaModelo(e), "");
});

test("sessão antiga (só voltas): a performance fala, os outros não têm dados", () => {
  const e = factosEquipa({ ...vazia, voltas: [volta(1, 90_000), volta(2, 89_000)] });
  assert.deepEqual(e.factos.map((f) => f.chave), ["melhor_volta"]);
  assert.deepEqual(e.semNada, []);
  assert.deepEqual(e.semDados, ESPECIALISTAS.filter((x) => x !== "performance"));
});

test("leitura que falha: desse especialista não se diz que não há dados nem que não há nada", () => {
  const e = factosEquipa({ ...base, equipa: undefined, resumo: undefined, consumo: undefined, setups: undefined, extras: undefined });
  assert.deepEqual([...new Set(e.factos.map((f) => f.especialista))], ["performance", "meteorologia"]);
  assert.deepEqual([e.semNada, e.semDados], [[], []]);
});

test("com os extras da volta, os pneus, a energia e os sistemas não estão 'sem dados': estão no separador Carro", () => {
  // Um contrarrelógio da 0.2.3: o jogo não gasta pneus nem combustível, e o separador mostra o resto.
  const d: DadosEquipa = { ...vazia, tipo_sessao: "contra-relogio", voltas: [volta(1, 80_000)], consumo: [{ numero: 1, combustivel_kg: 0, desgaste_pct: 0, composto: 16 }] };
  const tres = ["pneus", "energia", "sistemas"] as const;
  assert.deepEqual(tres.map((id) => estado(d, id)), ["dados", "dados", "dados"]);
  assert.deepEqual(tres.map((id) => estado({ ...d, extras: true }, id)), [null, null, null]);
  // Nem se diz ao engenheiro do debrief que não há; os outros continuam como estavam.
  const modelo = factosParaModelo(factosEquipa({ ...d, extras: true }));
  assert.match(modelo, /No data recorded: /);
  assert.doesNotMatch(modelo, /No data recorded: [^\n]*(tyres|fuel|car systems)/);
  assert.deepEqual(factosEquipa({ ...d, extras: true }).semDados, ["spotter", "diretor", "estratega", "meteorologia", "setup"]);
  // A leitura falhou: não se afirma. E o que se mediu diz-se na mesma.
  assert.equal(estado({ ...d, extras: undefined }, "pneus"), null);
  assert.deepEqual(factosEquipa({ ...base, extras: true }), factosEquipa(base));
  assert.equal(estado({ ...vazia, equipa: [linha("spotter")], extras: true }, "sistemas"), "nada");
  // Em corrida, as paragens e os pneus de cada volta também lá estão: o estratega cala-se.
  assert.equal(estado({ ...d, tipo_sessao: "corrida" }, "estratega"), "dados");
  assert.equal(estado({ ...d, tipo_sessao: "corrida", extras: true }, "estratega"), null);
});

test("performance: empate é da primeira volta, volta inválida não conta, uma só volta di-lo", () => {
  assert.match(de({ ...vazia, voltas: [volta(3, 80_000), volta(1, 80_000), volta(2, 70_000, false)] }, "performance"), /^Melhor volta: a 1, em 1:20,000 \(entre 2 /);
  assert.equal(de({ ...vazia, voltas: [volta(4, 80_000), volta(5, null)] }, "performance"), "Uma só volta válida com tempo: a 4, em 1:20,000.");
  assert.equal(estado({ ...vazia, voltas: [volta(1, null)] }, "performance"), "dados");
  // Voltas anuladas também têm tempo: diz-se que são as válidas que se contam (contrarrelógio com
  // cinco tempos e só uma volta válida).
  const anuladas = [volta(1, 94_000, false), volta(2, 98_000, false), volta(3, 95_000), volta(4, 93_000, false), volta(5, 92_000, false)];
  assert.equal(de({ ...vazia, voltas: anuladas }, "performance"), "Uma só volta válida com tempo: a 3, em 1:35,000.");
});

test("performance: com todas as voltas anuladas não está 'sem dados'", () => {
  const curvas = [{ curva: 1, delta_ms: 100 }];
  const d = { ...vazia, voltas: [volta(1, 80_000, false), { ...volta(2, 81_000, false), corner_metrics: curvas }] };
  assert.equal(de(d, "performance"), "2 voltas com tempo, nenhuma válida.");
  assert.match(factosParaModelo(factosEquipa(d)), /performance: 2 timed laps, none valid\./);
  assert.equal(estado({ ...vazia, voltas: [{ ...volta(1, null, false), corner_metrics: curvas }] }, "performance"), null);
});

test("performance: a curva só se diz com 3 voltas comparadas e perda que se veja", () => {
  const com = (ds: (number | null)[]) => ds.map((delta_ms, i) => ({ ...volta(i + 1, 90_000), corner_metrics: [{ curva: 4, delta_ms }] }));
  const chaves = (ds: (number | null)[]) => factosEquipa({ ...vazia, voltas: com(ds) }).factos.map((f) => f.chave);
  assert.deepEqual(chaves([100, 200, 300]), ["melhor_volta", "curva_perde"]);
  assert.deepEqual(chaves([100, 200, null]), ["melhor_volta"]);
  assert.deepEqual(chaves([10, 15, 19]), ["melhor_volta"]);
  assert.deepEqual(chaves([-100, -200, -300]), ["melhor_volta"]);
});

/** Voltas sintéticas a partir da 1, todas válidas e com o mesmo tempo: a travagem (e a velocidade
 *  mínima) da curva 3 em cada uma (`null` = por medir nessa volta) e as curvas 1, 2 e 4, em que a
 *  travagem muda `m` metros e a velocidade mínima 1 km/h. */
const naCurva3 = (travagens: (number | null)[], { vmins = [], m = 2, outras = [1, 2, 4] }: { vmins?: number[]; m?: number; outras?: number[] } = {}) =>
  travagens.map((travagem_m, i) => ({
    ...volta(i + 1, 90_000),
    corner_metrics: [
      ...outras.map((curva) => ({ curva, delta_ms: null, travagem_m: curva * 1000 + (i % 2) * m, vmin_kmh: 100 + (i % 2) })),
      ...(travagem_m === null ? [] : [{ curva: 3, delta_ms: null, travagem_m, vmin_kmh: vmins[i] ?? 120 }]),
    ],
  }));
/** Uma sessão da app 0.2.2 em que se sabe que não choveu: a equipa ficou gravada e a meteorologia não
 *  disse nada. */
const seca: DadosEquipa = { ...vazia, condicoes: { inicio: "seco", curvas: "oficiais" }, equipa: [linha("performance")] };
const variou = (d: Partial<DadosEquipa>) => factosEquipa({ ...seca, ...d }).factos.find((f) => f.chave.startsWith("curva_varia"));
/** A primeira volta (540 m) não conta; as outras mudam 20, 16, 24, 20, 22 e 20 m. */
const VARIA = [540, 500, 520, 504, 528, 508, 530, 510];

test("a curva onde mais variou: metros de uma volta para a outra, sem a primeira volta", () => {
  const f = variou({ voltas: naCurva3(VARIA) });
  assert.deepEqual([f?.especialista, f?.chave, f?.valores, f?.medidas], ["performance", "curva_varia_travagem", { curva: 3, m: 20 }, 7]);
  assert.match(de({ ...seca, voltas: naCurva3(VARIA) }, "performance"),
    / A curva 3 foi onde mais variaste: o ponto onde travaste ou levantaste o pé mudou uns 20 m de uma volta para a outra \(7 voltas medidas\)\.$/);
  assert.match(factosParaModelo(factosEquipa({ ...seca, voltas: naCurva3(VARIA) })),
    /braking \(or lift\) point changed most from one lap to the next at T3, by about 20 m \(7 laps measured\)/);
  // Menos do que o erro da leitura, ou poucas voltas seguidas: não se diz nada.
  assert.equal(variou({ voltas: naCurva3([500, 500, 509, 500, 509, 500, 509, 500]) }), undefined);
  assert.equal(variou({ voltas: naCurva3(VARIA.slice(0, 7)) }), undefined, "cinco pares");
  assert.equal(variou({ voltas: naCurva3([540, 500, 520, 504, null, 528, 508, 530, 510]) }), undefined, "os pares são de voltas seguidas");
  // Travar cada vez mais tarde aos poucos (combustível a descer) não é variar.
  assert.equal(variou({ voltas: naCurva3([500, 505, 510, 515, 520, 525, 530, 535]) }), undefined);
});

test("a curva onde mais variou: só se destacar das outras", () => {
  // Quem muda quase o mesmo em todas não tem uma curva a apontar.
  assert.equal(variou({ voltas: naCurva3(VARIA, { m: 10 }) }), undefined);
  assert.equal(variou({ voltas: naCurva3(VARIA, { m: 20 }) }), undefined);
  assert.equal(variou({ voltas: naCurva3(VARIA, { outras: [1, 2] }) }), undefined, "com três curvas não há com que comparar");
  // Com mais voltas basta destacar-se menos (6 pares: 4,3 vezes; 18 pares: 2,9 vezes).
  const muitas = [700, ...Array.from({ length: 19 }, (_, i) => 500 + (i % 2) * 20)];
  assert.deepEqual(variou({ voltas: naCurva3(muitas, { m: 6 }) })?.valores, { curva: 3, m: 20 });
  assert.equal(variou({ voltas: naCurva3(muitas.slice(0, 8), { m: 6 }) }), undefined);
});

/** Números ao acaso sempre iguais (mulberry32) e, com eles, uma distribuição normal de desvio 1. */
const acaso = (semente: number) => {
  const um = () => {
    semente = (semente + 0x6d2b79f5) | 0;
    let t = Math.imul(semente ^ (semente >>> 15), 1 | semente);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  return () => Math.sqrt(-2 * Math.log(1 - um())) * Math.cos(2 * Math.PI * um());
};

test("a curva onde mais variou: quem varia o mesmo em todas quase nunca ouve o nome de uma, por acaso", () => {
  // Pior caso das contas de `destaca`: 4 curvas e 8 voltas limpas. Desvio de 12 m na travagem e de
  // 6 km/h na mínima, igual em todas; na segunda conta, a curva 1 varia o quádruplo.
  const n = acaso(1);
  const quantas = (vezes: number, m: number, kmh: number) => Array.from({ length: 1000 }, () => variou({
    voltas: Array.from({ length: 9 }, (_, i) => ({
      ...volta(i + 1, 90_000),
      corner_metrics: [1, 2, 3, 4].map((curva) => {
        const x = curva === 1 ? vezes : 1;
        return { curva, delta_ms: null, travagem_m: Math.round(curva * 1000 + n() * m * x), vmin_kmh: Math.round(120 + n() * kmh * x) };
      }),
    })),
  })).filter((f) => f && (vezes === 1 || f.valores.curva === 1)).length;
  const porAcaso = quantas(1, 12, 6);
  assert.ok(porAcaso <= 40, `${porAcaso} em 1000 sessões sem nenhuma curva diferente`);
  const certas = quantas(4, 5, 2.5);
  assert.ok(certas >= 400, `${certas} em 1000 com uma curva quatro vezes pior`);
});

test("a curva onde mais variou: um salto de 100 m é má medida, não é o piloto", () => {
  // Pares que contam: 12, 14, 12, 14, 12, 14 e 14 m; os dois com a volta dos 640 m não.
  const f = variou({ voltas: naCurva3([500, 500, 512, 498, 640, 510, 498, 512, 500, 514, 500]) });
  assert.deepEqual([f?.valores, f?.medidas], [{ curva: 3, m: 14 }, 9]);
  assert.equal(variou({ voltas: naCurva3([500, 500, 502, 498, 640, 501, 499, 502, 500, 501, 500]) }), undefined);
  // Muitas voltas com a travagem noutro sítio: essa curva não se mede bem e fica de fora.
  const chicane = [500, 500, 520, 500, 640, 520, 500, 640, 520, 500, 640, 500, 520, 640, 500, 520, 640, 520, 500, 520];
  assert.equal(variou({ voltas: naCurva3(chicane) }), undefined);
});

test("a curva onde mais variou: duas travagens a menos de 100 m uma da outra também não são o piloto", () => {
  // Uma chicane com as travagens a 60, 80 e 99 m: a app mede ora a primeira, ora a segunda.
  for (const salto of [60, 80, 99]) {
    const metade = Array.from({ length: 10 }, (_, i) => 3000 + (i % 2) * salto);
    assert.equal(variou({ voltas: naCurva3(metade) }), undefined, `metade das voltas a ${salto} m`);
    const algumas = Array.from({ length: 10 }, (_, i) => 3000 + (i % 3 === 0 ? salto : i % 2));
    assert.equal(variou({ voltas: naCurva3(algumas) }), undefined, `uma em cada três a ${salto} m`);
    // Uma só volta assim sai e as outras contam: 12, 14, 12, 14, 12, 14 e 14 m.
    const f = variou({ voltas: naCurva3([500, 500, 512, 498, 500 + salto, 510, 498, 512, 500, 514, 500]) });
    assert.deepEqual([f?.valores, f?.medidas], [{ curva: 3, m: 14 }, 9], `uma volta a ${salto} m`);
  }
  // A velocidade mínima não depende de onde se travou: continua a contar.
  const vmins = Array.from({ length: 10 }, (_, i) => 120 + (i % 2) * 10);
  assert.deepEqual(variou({ voltas: naCurva3(vmins.map((_, i) => 3000 + (i % 2) * 80), { vmins }) })?.valores, { curva: 3, kmh: 10 });
});

test("a curva onde mais variou: antes da 0.2.2 a travagem não serve, a velocidade mínima sim", () => {
  // Até à 0.2.1 bastava largar o travão um instante para a travagem ficar medida metros à frente.
  const vmins = [120, 120, 130, 121, 131, 120, 130, 120];
  for (const d of [{ condicoes: { inicio: "seco" } }, { condicoes: null }, { jogo: "acc" }]) {
    assert.equal(variou({ ...d, voltas: naCurva3(VARIA) }), undefined, JSON.stringify(d));
    assert.deepEqual(variou({ ...d, voltas: naCurva3(VARIA, { vmins }) })?.valores, { curva: 3, kmh: 10 }, JSON.stringify(d));
  }
});

test("a curva onde mais variou: só voltas a ritmo normal, sem boxes nem anuladas", () => {
  const com = (n: number, o: object) => naCurva3(VARIA).map((v) => (v.numero === n ? { ...v, ...o } : v));
  assert.equal(variou({ voltas: com(4, { valida: false }) }), undefined);
  assert.equal(variou({ voltas: com(4, { tempo_ms: 97_000 }) }), undefined, "7 % mais lenta: trânsito, boxes ou Safety Car");
  assert.ok(variou({ voltas: com(4, { tempo_ms: 96_000 }) }));
  // Sem tempo oficial só conta a volta com consumo medido (sem boxes nem flashbacks).
  assert.equal(variou({ voltas: com(4, { tempo_ms: null }) }), undefined);
  const consumo = [{ numero: 4, combustivel_kg: 1.5, desgaste_pct: null, composto: null }];
  assert.ok(variou({ voltas: com(4, { tempo_ms: null }), consumo }));
  assert.equal(variou({ voltas: com(4, { tempo_ms: null }), consumo: [{ ...consumo[0], combustivel_kg: null }] }), undefined);
  // As voltas de uma troca de pneus que não se sabe bem onde foi também não.
  const c = (numero: number, composto: number) => ({ numero, combustivel_kg: 1.5, desgaste_pct: 2, composto });
  assert.equal(variou({ voltas: naCurva3(VARIA), tipo_sessao: "corrida", consumo: [c(3, 17), c(5, 18)] }), undefined);
  assert.ok(variou({ voltas: naCurva3(VARIA), tipo_sessao: "corrida", consumo: [c(3, 17), c(5, 17)] }));
});

test("a curva onde mais variou: a velocidade mínima também conta; com chuva não se diz", () => {
  const d = { voltas: naCurva3([500, 500, 502, 500, 502, 500, 502, 500], { vmins: [120, 120, 130, 121, 131, 120, 130, 120] }) };
  assert.deepEqual([variou(d)?.chave, variou(d)?.valores], ["curva_varia_vmin", { curva: 3, kmh: 10 }]);
  assert.match(de({ ...seca, ...d }, "performance"), /a velocidade mínima mudou uns 10 km\/h de uma volta para a outra/);
  assert.equal(variou({ ...d, condicoes: { inicio: "chuva-fraca" } }), undefined);
  assert.equal(variou({ ...d, consumo: [{ numero: 9, combustivel_kg: 1, desgaste_pct: 2, composto: 7 }] }), undefined);
});

test("sem se saber se choveu, não se fala da variação nem do ritmo", () => {
  const d = { ...stint([95_000, 90_000, 90_070, 90_090, 90_180, 90_230, 90_300, 90_350]) };
  const v = naCurva3(VARIA);
  const casos: [string, Partial<DadosEquipa>][] = [
    ["a leitura da equipa falhou", { equipa: undefined }],
    ["a app não gravou a equipa", { equipa: null }],
    ["a do consumo falhou", { consumo: undefined }],
    ["começou a chover", { equipa: [linha("meteorologia", { ultima: ["rain.starting"], importante: ["rain.starting"] })] }],
    // Com a mesma prioridade a app fica com a frase mais recente: o sinal de chuva perdeu-se.
    ["depois de chover, nova previsão", { equipa: [linha("meteorologia", { ultima: ["rain.in.10"], importante: ["rain.in.10"] })] }],
    ["uma frase da meteorologia que o site não conhece", { equipa: [linha("meteorologia")] }],
  ];
  for (const [porque, o] of casos) {
    assert.equal(ritmo({ ...d, ...o }), undefined, porque);
    assert.equal(variou({ voltas: v, ...o }), undefined, porque);
  }
  assert.ok(ritmo(d) && variou({ voltas: v }), "com a equipa gravada e sem nada da meteorologia, não choveu");
});

/** Um stint sintético a partir da volta 1 (que não conta), com o mesmo composto e o consumo medido. */
const stint = (tempos: (number | null)[], composto = 17): Partial<DadosEquipa> => ({
  voltas: tempos.map((t, i) => volta(i + 1, t)),
  consumo: tempos.map((_, i) => ({ numero: i + 1, combustivel_kg: 1.5, desgaste_pct: 3, composto })),
});
const ritmo = (d: Partial<DadosEquipa>) => factosEquipa({ ...seca, ...d }).factos.find((f) => f.chave === "ritmo_stint");

test("ritmo no jogo de pneus: quanto se perde por volta, sem o dar todo ao pneu", () => {
  const cai = [95_000, 90_000, 90_070, 90_090, 90_180, 90_230, 90_300, 90_350];
  const f = ritmo(stint(cai));
  assert.deepEqual([f?.especialista, f?.valores, f?.medidas], ["pneus", { composto: 17, de: 2, ate: 8, ms: 58 }, 7]);
  assert.match(de({ ...seca, ...stint(cai) }, "pneus"),
    /Com os médios, da volta 2 à 8, cada volta foi em geral 0,058 s mais lenta do que a anterior \(7 voltas medidas\)\. Com menos combustível o carro fica mais rápido, por isso os pneus podem ter perdido mais do que isto\. O trânsito não se vê aqui\.$/);
  assert.match(factosParaModelo(factosEquipa({ ...seca, ...stint(cai) })),
    /on one set of mediums, laps 2 to 8, pace dropped about 58 ms per lap \(7 laps measured\); burning fuel makes the car faster, so the tyres may have lost more than this \(traffic unknown\)/);
  // Num stint maior, uma volta com trânsito quase não muda a conta; uma muito lenta nem entra.
  const maior = [95_000, 90_000, 90_070, 90_110, 90_190, 90_230, 90_310, 90_350, 90_430, 90_470, 90_550, 90_590];
  assert.deepEqual([ritmo(stint(maior))?.valores.ms, ritmo(stint(maior.with(5, 91_700)))?.valores.ms], [60, 60]);
  assert.equal(ritmo(stint(maior.with(5, 99_000)))?.medidas, 10);
});

test("ritmo no jogo de pneus: sem voltas que cheguem, ou sem se ver mais do que o acaso, não se diz", () => {
  const cai = [95_000, 90_000, 90_070, 90_090, 90_180, 90_230, 90_300, 90_350];
  assert.equal(ritmo(stint(cai.slice(0, 6))), undefined, "5 voltas limpas");
  assert.equal(ritmo(stint(cai.with(4, 91_500))), undefined, "com poucas voltas, uma com trânsito já não deixa saber");
  assert.equal(ritmo(stint([95_000, 90_300, 90_000, 90_400, 90_100, 90_350, 90_050, 90_420])), undefined, "sobe e desce");
  assert.equal(ritmo(stint([...cai].reverse())), undefined, "cada vez mais rápido");
  assert.equal(ritmo(stint([95_000, 90_000, 90_010, 90_020, 90_030, 90_040, 90_050, 90_060])), undefined, "menos de 20 ms por volta");
  // Sem consumo numa volta a meio pode ter havido uma paragem para o mesmo composto: são dois jogos.
  const d = stint(cai);
  assert.equal(ritmo({ ...d, consumo: d.consumo!.filter((c) => c.numero !== 5) }), undefined);
  assert.equal(ritmo({ ...d, consumo: d.consumo!.map((c) => ({ ...c, composto: c.numero < 5 ? 17 : 18 })) }), undefined);
  // Combustível desligado no jogo (a frase falava dele), pneus sem nome e chuva.
  assert.equal(ritmo({ ...d, consumo: d.consumo!.map((c) => ({ ...c, combustivel_kg: 0 })) }), undefined);
  assert.equal(ritmo({ ...d, jogo: "acc" }), undefined);
  assert.equal(ritmo({ ...d, condicoes: { inicio: "chuva-fraca" } }), undefined);
  assert.equal(ritmo({ ...d, tipo_sessao: "contra-relogio" }), undefined);
});

test("spotter: contactos; sem contactos nada a assinalar; o ruído da pista não se mostra", () => {
  const limpo = { contactos: 0, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0 };
  assert.equal(de({ ...vazia, resumo: { ...limpo, contactos: 1 } }, "spotter"), "1 contacto.");
  assert.equal(estado({ ...vazia, resumo: limpo }, "spotter"), "nada");
  assert.equal(estado(vazia, "spotter"), "dados");
  const ruido = [linha("spotter", { ultima: ["spot.clear"], importante: ["spot.left"] })];
  assert.equal(estado({ ...vazia, resumo: limpo, equipa: ruido }, "spotter"), "nada");
  assert.equal(de({ ...vazia, equipa: [linha("spotter", { importante: ["spot.car_stopped"] })] }, "spotter"), "Assinalou: “Carro parado na pista, cuidado”.");
});

test("o que só valia em pista não aparece no cartão: distâncias, combustível para tantas voltas, elogios", () => {
  const limpo = { contactos: 0, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0 };
  const diz = (id: IdEspecialista, ids: string[]) => {
    const d = { ...vazia, jogo: "f1-25", resumo: limpo, equipa: [linha(id, { ultima: ids })] };
    assert.ok(ids.every((x) => Object.hasOwn(d.frases, x)), `sem frase: ${ids}`);
    return factosEquipa(d).factos.filter((f) => f.especialista === id);
  };
  for (const [id, ids] of [
    ["estratega", ["gap.start", "gap.behind.8"]], ["energia", ["fuel.laps.12"]], ["performance", ["praise.good_lap"]],
    ["performance", ["fatigue.in_rhythm"]], ["spotter", ["flag.blue"]], ["spotter", ["flag.safety_car_in"]], ["spotter", ["flag.vsc_ending"]],
  ] as [IdEspecialista, string[]][]) assert.deepEqual(diz(id, ids), [], ids.join(" "));
  // O que continua a interessar depois da corrida fica.
  assert.equal(diz("pneus", ["tyres.rear_exit"]).length, 1);
  assert.equal(diz("estratega", ["plan.pit_window_open"]).length, 1);
});

test("quem o jogo não deixa ver fica 'sem dados', nunca 'sem nada'", () => {
  const limpo = { contactos: 0, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0 };
  const de0 = (jogo: string) => factosEquipa({ ...vazia, jogo, resumo: limpo, equipa: [linha("performance")] }).semNada;
  assert.deepEqual(de0("f1-25"), ["spotter", "diretor", "estratega", "meteorologia", "sistemas"]);
  assert.deepEqual(de0("acc"), ["spotter", "diretor"]);
  assert.deepEqual(de0("iracing"), ["spotter", "diretor"]);
  assert.deepEqual(de0("lmu"), []);
  assert.deepEqual(de0("jogo-novo"), []);
  assert.equal(de({ ...vazia, jogo: "lmu", resumo: { ...limpo, saidas_pista: 1 } }, "diretor"), "1 saída de pista.");
});

test("diretor: com penalizações nunca é 'sem nada', mesmo que a app não as tenha visto", () => {
  const limpo = { contactos: 0, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0 };
  for (const equipa of [null, undefined, [], [linha("spotter")]]) {
    const d = { ...vazia, equipa, resumo: { ...limpo, penalizacoes: 2 } };
    assert.equal(estado(d, "diretor"), "factos");
    assert.match(de(d, "diretor"), /^2 penalizações; o motivo não ficou gravado\.$/);
  }
  assert.equal(estado({ ...vazia, resumo: limpo }, "diretor"), "nada");
  // Sem o resumo não se sabe: a app não o ter na equipa não chega para dizer "nada".
  assert.equal(estado({ ...vazia, equipa: [linha("spotter")] }, "diretor"), "dados");
  assert.equal(estado({ ...vazia, equipa: [linha("spotter")], resumo: undefined }, "diretor"), null);
  assert.equal(de({ ...vazia, voltas: [volta(1, 80_000), volta(2, 81_000, false)], resumo: limpo }, "diretor"), "1 volta não contou para o jogo.");
  assert.equal(de({ ...vazia, resumo: { ...limpo, voltas_apagadas: 2, saidas_pista: 3 } }, "diretor"), "3 saídas de pista. 2 voltas não contaram para o jogo.");
});

test("pneus e energia: média por composto com quantas voltas; outros jogos sem nome de composto", () => {
  const c = (numero: number, combustivel_kg: number | null, desgaste_pct: number | null, composto: number | null) => ({ numero, combustivel_kg, desgaste_pct, composto });
  const consumo = [c(1, 1.5, 2, 18), c(2, null, 3, 18), c(3, 1.6, 4, 18), c(4, null, null, 16)];
  assert.equal(de({ ...vazia, consumo }, "pneus"), "Duros: 3,00% de desgaste por volta no pneu mais gasto (3 voltas medidas).");
  assert.equal(de({ ...vazia, consumo }, "energia"), "1,550 kg de combustível por volta (só 2 voltas medidas).");
  assert.equal(de({ ...vazia, consumo: [c(1, 2, 1.234, 18)], jogo: "acc" }, "pneus"), "1,23% de desgaste por volta no pneu mais gasto (só 1 volta medida).");
  assert.equal(de({ ...vazia, consumo: [c(1, 2, null, 99)] }, "energia"), "2,000 kg de combustível por volta (só 1 volta medida).");
  assert.equal(estado({ ...vazia, consumo: [c(1, 2, null, 16)] }, "pneus"), "dados");
  assert.equal(estado({ ...vazia, consumo: undefined }, "energia"), null);
  // Pneus de chuva: a frase fala do pneu, não do tempo.
  assert.match(de({ ...vazia, consumo: [c(1, null, 2, 8)] }, "pneus"), /^Pneus de chuva: 2,00%/);
  assert.match(de({ ...vazia, consumo: [c(1, null, 2, 8)] }, "pneus", "es"), /^Neumáticos de lluvia: 2,00 %/);
  // Vários pneus sem nome não se misturam numa média; o que tem nome diz-se na mesma.
  const varios = [c(1, null, 2, 12), c(2, null, 6, 11), c(3, null, 4, null)];
  assert.equal(estado({ ...vazia, consumo: varios }, "pneus"), null);
  assert.equal(de({ ...vazia, consumo: [...varios, c(4, null, 3, 16)] }, "pneus"), "Macios: 3,00% de desgaste por volta no pneu mais gasto (só 1 volta medida).");
});

test("pneus e energia: contrarrelógio e consumo desligado são 'sem dados', não 0,00%", () => {
  const c = (numero: number, combustivel_kg: number, desgaste_pct: number) => ({ numero, combustivel_kg, desgaste_pct, composto: 16 });
  for (const d of [
    { ...vazia, tipo_sessao: "contra-relogio", consumo: [c(1, 0, 0), c(2, 0, 0)] },
    { ...vazia, tipo_sessao: "contra-relogio", consumo: [c(1, 1.3, 2)] },
    { ...vazia, consumo: [c(1, 0, 0), c(2, -1, 30), c(3, 11, 0)] },
  ]) {
    assert.deepEqual([estado(d, "pneus"), estado(d, "energia")], ["dados", "dados"]);
    assert.doesNotMatch(factosParaModelo(factosEquipa({ ...d, voltas: [volta(1, 80_000)] })), /wear|kg per lap/);
  }
  assert.equal(de({ ...vazia, consumo: [c(1, 0, 0), c(2, 1.5, 3)] }, "energia"), "1,500 kg de combustível por volta (só 1 volta medida).");
});

test("estratega: sem saber a volta certa diz o intervalo; fora da corrida não há paragens", () => {
  const semTempos = { ...base, voltas: base.voltas.map((v) => ({ ...v, s1_ms: null, s3_ms: null })) };
  assert.equal(de(semTempos, "estratega"), "Mudaste de médios para macios entre as voltas 7 e 13.");
  // Duas voltas lentas no mesmo intervalo (ex.: Safety Car): não se adivinha qual foi.
  const duas = { ...base, voltas: base.voltas.map((v) => (v.numero === 9 ? { ...v, s1_ms: 45_000 } : v)) };
  assert.equal(de(duas, "estratega"), "Mudaste de médios para macios entre as voltas 7 e 13.");
  assert.equal(de({ ...base, tipo_sessao: "treino" }, "estratega"), "Assinalou: “Janela de paragem aberta”.");
});

test("estratega: em corrida, não ver uma troca nunca é 'sem nada a assinalar'", () => {
  const sem = { ...base, equipa: [linha("sistemas")] };
  assert.equal(estado({ ...sem, consumo: undefined }, "estratega"), null);
  assert.equal(estado({ ...sem, consumo: [] }, "estratega"), "dados");
  // O mesmo composto do princípio ao fim não prova que não houve paragem.
  assert.equal(estado({ ...sem, consumo: base.consumo!.map((c) => ({ ...c, composto: 17 })) }, "estratega"), "dados");
  assert.equal(estado({ ...sem, consumo: base.consumo!.filter((c) => c.composto === 17), tipo_sessao: "sprint" }, "estratega"), "dados");
  assert.equal(estado({ ...sem, tipo_sessao: "treino" }, "estratega"), "nada");
});

test("estratega: um despiste não passa por paragem quando há voltas sem setores", () => {
  const c = (numero: number, composto: number) => ({ numero, combustivel_kg: 1.3, desgaste_pct: 3, composto });
  const v = (numero: number, s1_ms: number | null, s3_ms: number | null) => ({ ...volta(numero, null), s1_ms, s3_ms });
  const d = (voltas: ReturnType<typeof v>[]) => de({ ...vazia, tipo_sessao: "corrida", voltas, consumo: [c(3, 17), c(9, 18)] }, "estratega");
  const normais = [3, 4, 5, 6, 7, 8, 9].map((n) => v(n, 28_000, 29_000));
  const com = (mudar: Record<number, [number | null, number | null]>) => normais.map((x) => (mudar[x.numero] ? v(x.numero, ...mudar[x.numero]) : x));
  // Despiste de 15,5 s no fim da 4; a paragem foi entre a 6 e a 7, que não têm setores.
  assert.equal(d(com({ 4: [28_000, 44_500], 6: [null, null], 7: [null, null] })), "Mudaste de médios para duros entre as voltas 3 e 9.");
  // Perdeu dos dois lados da meta: foi ali, mesmo com voltas por medir.
  assert.equal(d(com({ 4: [28_000, 34_000], 5: [46_000, 29_000], 7: [null, null] })), "Paragem entre as voltas 4 e 5: de médios para duros.");
  // Todas medidas e só um par lento: foi ali, ainda que o tempo se tenha perdido só de um lado.
  assert.equal(d(com({ 5: [46_000, 29_000] })), "Paragem entre as voltas 4 e 5: de médios para duros.");
});

test("meteorologia: com sinal de chuva não diz que não se sabe se chegou", () => {
  const m = (o: Partial<LinhaEquipa>, extra: Partial<DadosEquipa> = {}) =>
    de({ ...vazia, equipa: [linha("meteorologia", o)], ...extra }, "meteorologia");
  assert.equal(m({ importante: ["rain.in.5"] }), "Chuva prevista a 5 min; não ficou gravado se chegou.");
  assert.equal(m({ importante: ["rain.in.5"], ultima: ["rain.drying"] }), "Chuva prevista a 5 min.");
  assert.equal(m({ importante: ["rain.in.5"] }, { condicoes: { inicio: "seco", fim: "chuva-fraca" } }), "Chuva prevista a 5 min.");
  assert.equal(m({ importante: ["rain.in.5"] }, { consumo: [{ numero: 1, combustivel_kg: 1, desgaste_pct: null, composto: 7 }] }), "Chuva prevista a 5 min.");
  assert.equal(m({ importante: ["rain.starting"] }), "Assinalou: “Começa a chover”.");
  assert.equal(estado({ ...vazia, equipa: [linha("spotter")] }, "meteorologia"), "nada");
  assert.equal(estado(vazia, "meteorologia"), "dados");
});

test("setup: só o que mudou, sem o combustível; três no máximo e quantas mais", () => {
  const s = (numero: number, setup: unknown) => ({ numero, setup });
  assert.equal(estado({ ...vazia, setups: [s(1, { asa_frente: 1, combustivel: 30 }), s(2, { asa_frente: 1, combustivel: 28 })] }, "setup"), "nada");
  assert.equal(estado(vazia, "setup"), "dados");
  assert.equal(estado({ ...vazia, setups: undefined }, "setup"), null);
  assert.equal(de({ ...vazia, setups: [s(3, { pneus_psi: { fe: 24 } }), s(1, { pneus_psi: { fe: 23.5 } })] }, "setup"),
    "Pressão dos pneus (PSI), dianteiro esquerdo: de 23,5 para 24, entre as voltas 1 e 3.");
  const muitas = de({ ...vazia, setups: [s(1, { asa_frente: 1, asa_tras: 1, lastro: 1, barra_tras: 1 }), s(2, { asa_frente: 2, asa_tras: 2, lastro: 2, barra_tras: 2 })] }, "setup");
  assert.match(muitas, /E mais 1 alteração\.$/);
  // Uma só volta com setup, ou setups que não se leem: não se sabe se mudou.
  assert.equal(estado({ ...vazia, setups: [s(1, { asa_frente: 1 })] }, "setup"), "dados");
  assert.equal(estado({ ...vazia, setups: [s(1, null), s(2, "x"), s(3, [])] }, "setup"), "dados");
  assert.match(factosParaModelo(factosEquipa({ ...vazia, setups: [s(3, { asa_frente: 3 }), s(9, { asa_frente: 5 })] })), /asa_frente 3 to 5 somewhere between laps 3 and 9/);
});

test("setup em corrida no F1 25: a volta em que o jogo mandou outro setup não conta como mudança", () => {
  const s = (numero: number, o: Record<string, unknown> = {}) => ({ numero, setup: { asa_frente: 20, asa_tras: 18, barra_tras: 5, reparticao_travoes: 55, pneus_psi: { fe: 23 }, ...o } });
  // Volta 3, a da paragem: tudo diferente; na 4 volta o certo, com a asa da frente mexida na paragem.
  const trocado = s(3, { asa_frente: 30, asa_tras: 10, barra_tras: 12, reparticao_travoes: 60, pneus_psi: { fe: 25 } });
  const corrida: DadosEquipa = { ...vazia, tipo_sessao: "corrida" };
  assert.equal(estado({ ...corrida, setups: [s(1), s(2), trocado, s(4)] }, "setup"), "nada");
  assert.equal(de({ ...corrida, setups: [s(1), s(2), trocado, s(4, { asa_frente: 22 })] }, "setup"), "Asa da frente: de 20 para 22, entre as voltas 2 e 4.");
  assert.equal(de({ ...corrida, setups: [s(1), s(2, { reparticao_travoes: 56 })] }, "setup"), "Repartição da travagem: de 55 para 56 na volta 2.");
  // Fora da corrida, ou noutro jogo, pode mudar-se tudo.
  for (const o of [{ tipo_sessao: "treino" }, { tipo_sessao: "corrida", jogo: "iracing" }]) {
    assert.match(de({ ...vazia, ...o, setups: [s(1), s(2), trocado, s(4)] }, "setup"), /na volta 3/);
  }
  // Uma de cada: não se sabe qual é a certa, por isso nem se diz que mudou nem se mostra nenhuma.
  assert.equal(estado({ ...corrida, setups: [s(1), trocado] }, "setup"), "dados");
  assert.deepEqual([setupsDoPiloto([s(1), trocado], corrida), setupsDoPiloto([], corrida)], [[], []]);
});

test("sistemas: a asa da frente partida que nenhuma volta guarda não se diz que ficou assim", () => {
  const d: DadosEquipa = { ...vazia, extras: true, equipa: [linha("sistemas", { importante: ["damage.front_wing"], ultima: ["damage.front_wing"] })] };
  assert.equal(de(d, "sistemas"), "Dano na asa da frente.");
  const com = (o: Partial<DadosEquipa>) => estado({ ...d, voltas: [volta(1, 80_000), volta(2, 80_000)], ...o }, "sistemas");
  assert.equal(com({ asaFrente: { danoPct: 3, ate: 2 } }), null);
  // Não se sabe, há dano medido, os extras não chegam à última volta, ou o piloto abandonou: diz-se.
  const resumo = { contactos: 0, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0, terminou: false };
  for (const o of [{ asaFrente: null }, { asaFrente: { danoPct: 20, ate: 2 } }, { asaFrente: { danoPct: 3, ate: 1 } }, { asaFrente: { danoPct: 3, ate: 2 }, resumo }]) {
    assert.equal(com(o), "factos", JSON.stringify(o));
  }
});

test("sistemas: dano, outra frase, ou nada; uma frase que o site não conhece não aparece", () => {
  assert.equal(de({ ...vazia, equipa: [linha("sistemas", { ultima: ["damage.front_wing"] })] }, "sistemas"), "Dano na asa da frente.");
  assert.equal(estado({ ...vazia, equipa: [linha("spotter")] }, "sistemas"), "nada");
  assert.equal(estado(vazia, "sistemas"), "dados");
  // Observou, mas a frase não ficou: não é "sem nada", e não se mostra um aviso vazio.
  for (const ultima of [[], ["nao.existe"]]) {
    assert.equal(estado({ ...vazia, equipa: [linha("sistemas", { ultima })] }, "sistemas"), "dados");
  }
});

test("as frases existem nas 4 línguas, sem chavetas por preencher e com singular", () => {
  const f = (especialista: IdEspecialista, chave: ChaveFacto, valores: Facto["valores"], medidas: number | null = null): Facto => ({ especialista, chave, valores, medidas, importancia: 2 });
  const todos: Facto[] = [
    ...factosEquipa(base).factos,
    f("performance", "melhor_volta", { volta: 1, ms: 80_000 }, 1), f("spotter", "contactos", { n: 1 }), f("diretor", "penalizacoes", { n: 1 }),
    f("diretor", "saidas_pista", { n: 2 }), f("diretor", "voltas_anuladas", { n: 1 }), f("diretor", "voltas_anuladas", { n: 2 }),
    f("pneus", "desgaste_sem_composto", { pct: 1 }, 1), f("estratega", "mudou_pneus", { de: 1, ate: 4, a: 16, b: 18 }),
    f("performance", "curva_varia_vmin", { curva: 3, kmh: 12 }, 1), f("performance", "curva_varia_travagem", { curva: 3, m: 12 }, 2),
    f("pneus", "ritmo_stint", { composto: 18, de: 2, ate: 9, ms: 60 }, 7),
    f("performance", "sem_valida", { n: 1 }), f("performance", "sem_valida", { n: 2 }),
    f("setup", "setup_mudou_entre", { campo: "asa_frente", de: 3, para: 5, antes: 3, volta: 9 }),
    f("meteorologia", "chuva_aviso", { min: 5 }), f("setup", "setup_mais", { n: 1 }), f("setup", "setup_mais", { n: 4 }),
    ...factosEquipa(comCarro).factos,
    ...[0, 1].map((n) => f("energia", "combustivel_sobra", { kg: 0.42, n }, 9)), f("energia", "bateria_vazia", { n: 7, total: 9, voltas: "1,2,3,4,5,6,7" }, 9),
    ...[0, 1].flatMap((meta) => [
      f("energia", "reta_gasta", { de: 4, ate: 1, meta, pct: 31 }, 7), f("energia", "reta_vazia", { de: 4, ate: 1, meta, n: 4, total: 7 }, 7),
      f("energia", "reta_tempo", { de: 4, ate: 1, meta, ms: 52 }, 7),
    ]),
  ];
  const chaves = Object.keys(textos("pt").factos);
  for (const l of REGISTO_LINGUAS.map((x) => x.caminho)) {
    const t = textos(l);
    assert.deepEqual(Object.keys(t.factos), chaves, l);
    for (const x of todos) {
      const s = fraseFacto(x, t, l === "en" ? "." : ",");
      assert.doesNotMatch(s, /[{}]|undefined|NaN/, `${l} ${x.chave}: ${s}`);
      if (l !== "en") assert.doesNotMatch(s, /\d\.\d/, `${l}: ${s}`);
      // O número não se separa da unidade no fim da linha.
      assert.doesNotMatch(s, /\d (s|m|km\/h|min|kg|°C|%|voltas?|vueltas?|laps?|contac?tos?|contacts?)(?![\p{L}])/u, `${l}: ${s}`);
    }
    assert.ok(dicionario(l).conta.sessoes.equipa.semDados.includes("{lista}") && dicionario(l).conta.sessoes.equipa.semNada.includes("{lista}"));
  }
  const diz = (chave: ChaveFacto, valores: Facto["valores"], l = "pt") => fraseFacto(f("energia", chave, valores, 9), textos(l), l === "en" ? "." : ",").replaceAll("\u00a0", " ");
  assert.equal(diz("combustivel_sobra", { kg: 0.42, n: 0 }), "Acabaste com 0,4 kg de combustível, menos do que gastas numa volta.");
  assert.equal(diz("combustivel_sobra", { kg: 1.9, n: 1 }, "en"), "You finished with 1.9 kg of fuel, enough for 1 more lap.");
  assert.equal(diz("bateria_vazia", { n: 7, total: 9, voltas: "1,2,3,4,5,6,7" }, "es"), "Pasaste por meta con la batería casi vacía en 7 de las 9 vueltas medidas.");
  assert.equal(diz("reta_vazia", { de: 4, ate: 1, meta: 1, n: 4, total: 7 }), "Chegaste quase sem bateria ao fim da reta da meta, em 4 das 7 voltas que vimos.");
  assert.equal(diz("reta_tempo", { de: 4, ate: 5, meta: 0, ms: 52 }, "br"), "Nas voltas em que você gastou mais bateria entre a curva 4 e a curva 5, levou 0,05 s a menos ali.");
  assert.equal(de({ ...base, frases: frases("en-GB") }, "diretor", "en", "."), "2 penalties; the reason was not recorded. Off track once.");
  assert.equal(de({ ...base, frases: frases("es-ES") }, "estratega", "es"), "Parada entre las vueltas 10 y 11: de medios a blandos.");
  assert.equal(de({ ...base, frases: frases("pt-BR") }, "spotter", "br").startsWith("4 contatos. Registrou: “"), true);
});

test("texto para o modelo: curto, com as voltas medidas e sem causas", () => {
  const t = factosParaModelo(factosEquipa(base), textos("pt").campos);
  assert.match(t, /^Team facts/);
  assert.match(t, /tyres: mediums wear 3\.25% per lap on the most worn tyre \(2 laps measured, too few to be sure\); softs wear 5\.50%/);
  assert.match(t, /fuel 1\.345 kg per lap \(8 laps measured\)/);
  assert.match(t, /2 penalties, reason not recorded; 1 off-track\./);
  assert.match(t, /pit stop between laps 10 and 11, mediums to softs/);
  assert.ok(t.length < 1400, String(t.length));
  const carro = factosParaModelo(factosEquipa(comCarro), textos("pt").campos);
  assert.match(carro, /finished with 6\.8 kg of fuel, enough for 5 more laps \(11 laps measured\)/);
  assert.match(carro, /battery almost empty at the line on 4 of 12 laps measured \(laps 2, 3, 5, 9\)/);
  assert.match(carro, /most worn tyre at the stop: rear left, 14% after 6 laps on that set/);
  assert.doesNotMatch(carro, /undefined|NaN|null/);
  const pouco = factosParaModelo(factosEquipa({ ...vazia, voltas: [volta(1, 80_000)], resumo: { contactos: 0, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0 } }));
  assert.match(pouco, /Nothing to report: spotter, sporting director\.\nNo data recorded: tyres, /);
});
