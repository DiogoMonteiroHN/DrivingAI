import assert from "node:assert/strict";
import { test } from "node:test";
import { REGISTO_LINGUAS } from "../i18n/linguas.ts";
import { dicionario, frases, leiturasMonza, monza } from "./equipa-exemplo.ts";
import { type ChaveFacto, type DadosEquipa, type Facto, factosEquipa, factosParaModelo, fraseFacto } from "./equipa-factos.ts";
import { ESPECIALISTAS, type IdEspecialista, type LinhaEquipa } from "./equipa-sessao.ts";

const pt = frases("pt-PT");
const base: DadosEquipa = { ...monza, voltas: monza.laps, frases: pt, ...leiturasMonza };
/** Uma sessão sem nada: nem voltas, nem resumo, nem equipa. */
const vazia: DadosEquipa = {
  jogo: "f1-25", tipo_sessao: "treino", condicoes: null, voltas: [], frases: pt, equipa: null, resumo: null, consumo: [], setups: [], extras: false,
};
const textos = (l = "pt") => {
  const d = dicionario(l);
  return { factos: d.conta.sessoes.equipa.factos, compostos: { ...d.conta.estilo.compostos, ...d.conta.sessoes.equipa.compostos }, campos: d.biblioteca.nomesValores };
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
    performance: "Melhor volta: a 13, em 1:24,000 (entre 11 voltas válidas com tempo). A curva 8 é onde costumas perder mais tempo: 0,120 s por volta face à tua volta de referência (15 voltas medidas).",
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

test("spotter: contactos; sem contactos nada a assinalar; o ruído da pista não se mostra", () => {
  const limpo = { contactos: 0, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0 };
  assert.equal(de({ ...vazia, resumo: { ...limpo, contactos: 1 } }, "spotter"), "1 contacto.");
  assert.equal(estado({ ...vazia, resumo: limpo }, "spotter"), "nada");
  assert.equal(estado(vazia, "spotter"), "dados");
  const ruido = [linha("spotter", { ultima: ["spot.clear"], importante: ["spot.left"] })];
  assert.equal(estado({ ...vazia, resumo: limpo, equipa: ruido }, "spotter"), "nada");
  assert.equal(de({ ...vazia, equipa: [linha("spotter", { importante: ["spot.car_stopped"] })] }, "spotter"), "Assinalou: “Carro parado na pista, cuidado”.");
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
    f("performance", "sem_valida", { n: 1 }), f("performance", "sem_valida", { n: 2 }),
    f("setup", "setup_mudou_entre", { campo: "asa_frente", de: 3, para: 5, antes: 3, volta: 9 }),
    f("meteorologia", "chuva_aviso", { min: 5 }), f("setup", "setup_mais", { n: 1 }), f("setup", "setup_mais", { n: 4 }),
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
      assert.doesNotMatch(s, /\d (s|min|kg|°C|%|voltas?|vueltas?|laps?|contac?tos?|contacts?)(?![\p{L}])/u, `${l}: ${s}`);
    }
    assert.ok(dicionario(l).conta.sessoes.equipa.semDados.includes("{lista}") && dicionario(l).conta.sessoes.equipa.semNada.includes("{lista}"));
  }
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
  const pouco = factosParaModelo(factosEquipa({ ...vazia, voltas: [volta(1, 80_000)], resumo: { contactos: 0, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0 } }));
  assert.match(pouco, /Nothing to report: spotter, sporting director\.\nNo data recorded: tyres, /);
});
