// Todos os números são SINTÉTICOS: a corrida de Monza de equipa-exemplo.json e voltas inventadas aqui.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ESPECIALISTAS as DO_SERVIDOR, GRUPO_VOZ as GRUPO_SERVIDOR, LIMITES, REF } from "../../../supabase/functions/_shared/chamada-tipos.ts";
import { cortador, verificarFrase } from "../../../supabase/functions/_shared/chamada-regras.ts";
import { textoFalado } from "../../../supabase/functions/voz/falado.ts";
import {
  aberturaChamada, type DadosConversa, escolherParticipantes, GRUPO_VOZ, MAX_ABERTURA, MAX_CORPO, MAX_NOTAS, MAX_PARTICIPANTES, MAX_TEXTO_VALOR,
  MAX_VALORES, montarConversa, notasChamada, type TextosConversa, valoresChamada, type ValorConversa,
} from "./chamada-valores.ts";
import type { LinguaConversa } from "./conversa-tipos.ts";
import type { SessaoDebrief, VoltaDebrief } from "./debrief.ts";
import { dicionario, frases, leiturasMonza, monza } from "./equipa-exemplo.ts";
import { factosEquipa, type LeiturasEquipa } from "./equipa-factos.ts";
import { ESPECIALISTAS, type IdEspecialista } from "./equipa-sessao.ts";

const LINGUAS: [string, LinguaConversa, "," | "."][] = [["pt", "pt-PT", ","], ["br", "pt-BR", ","], ["es", "es-ES", ","], ["en", "en-GB", "."]];
const textos = ([caminho, lingua, sep]: (typeof LINGUAS)[number]): TextosConversa => {
  const d = dicionario(caminho);
  return {
    ...d.conta.sessoes.conversaDados, compostos: { ...d.conta.estilo.compostos, ...d.conta.sessoes.equipa.compostos },
    campos: d.biblioteca.nomesValores, lingua, sep,
  };
};
const PT = textos(LINGUAS[0]);
const VAZIAS: LeiturasEquipa = { equipa: null, resumo: null, consumo: [], setups: [], extras: false };
function dados(sessao: SessaoDebrief, leituras: LeiturasEquipa = VAZIAS, mais: Partial<DadosConversa> = {}, lingua: string = "pt-PT"): DadosConversa {
  const equipa = factosEquipa({ jogo: sessao.jogo, tipo_sessao: sessao.tipo_sessao, condicoes: sessao.condicoes, voltas: sessao.laps, frases: frases(lingua), ...leituras });
  return {
    sessao, mensagens: [], decisoes: [], ...mais,
    contexto: { contexto: "", equipa, pista: "Monza", voltas: sessao.laps, leituras, anteriores: [], programas: "", aChegar: false, ...mais.contexto },
  };
}
const volta = (numero: number, tempo_ms: number | null, mais: Partial<VoltaDebrief> = {}): VoltaDebrief =>
  ({ numero, tempo_ms, valida: true, s1_ms: null, s2_ms: null, s3_ms: null, microsetores_ms: null, corner_metrics: null, ...mais });
const com = (laps: VoltaDebrief[], mais: Partial<SessaoDebrief> = {}): SessaoDebrief => ({ ...monza, condicoes: null, ...mais, laps });
const de = (vs: ValorConversa[]) => Object.fromEntries(vs.map((v) => [v.ref, v.texto]));

/** Uma corrida de 70 voltas numa pista de 27 curvas, com tudo medido: muito mais do que cabe. */
const LONGA = com(Array.from({ length: 70 }, (_, i) => volta(i + 1, 90_000 + ((i * 37) % 900), {
  valida: i % 9 !== 4, anulada_m: i % 9 === 4 ? 1500 : null, s1_ms: 30_000 + i, s2_ms: 30_000 + ((i * 7) % 90), s3_ms: 30_000 + ((i * 11) % 70),
  corner_metrics: Array.from({ length: 27 }, (_, c) => ({ curva: c + 1, travagem_m: 100 * c + 40, vmin_kmh: 90 + c + (i % 7), aceleracao_m: 100 * c + 90 + (i % 23), delta_ms: ((i * 13 + c * 29) % 300) - 120 })),
})));

/** Corrida sintética, seca e com os números oficiais: na curva 3 o piloto varia a travagem (ou, com
 *  `minima`, a velocidade mínima) e perde ritmo de volta para volta no mesmo jogo de pneus. */
const variada = (minima = false): [SessaoDebrief, LeiturasEquipa] => {
  const trava = [540, 500, 520, 504, 528, 508, 530, 510];
  const tempos = [95_000, 90_000, 90_070, 90_090, 90_180, 90_230, 90_300, 90_350];
  const laps = tempos.map((tempo_ms, i) => volta(i + 1, tempo_ms, {
    corner_metrics: [1, 2, 3, 4].map((curva) => ({
      curva, delta_ms: null, aceleracao_m: null, travagem_m: curva === 3 && !minima ? trava[i] : curva * 1000 + (i % 2) * 2,
      vmin_kmh: (curva === 3 && minima ? 120 + (i % 2) * 20 : 100) + (i % 2),
    })),
  }));
  return [
    com(laps, { jogo: "f1-25", condicoes: { inicio: "seco", curvas: "oficiais" } }),
    // Com a equipa gravada e a meteorologia calada, sabe-se que não choveu.
    { ...VAZIAS, equipa: [{ id: "performance", observacoes: 1, ditas: 0, ultima: [], importante: [] }], consumo: laps.map((v) => ({ numero: v.numero, combustivel_kg: 1.5, desgaste_pct: 3, composto: 17 })) },
  ];
};

test("as listas e os limites são os do servidor", () => {
  assert.deepEqual([...ESPECIALISTAS].sort(), [...DO_SERVIDOR].sort());
  assert.deepEqual(GRUPO_VOZ, GRUPO_SERVIDOR);
  assert.deepEqual(
    [MAX_VALORES, MAX_TEXTO_VALOR, MAX_NOTAS, MAX_ABERTURA, MAX_PARTICIPANTES],
    [LIMITES.valores, LIMITES.valorTexto, LIMITES.notas, LIMITES.abertura, LIMITES.participantes],
  );
  assert.ok(MAX_CORPO < LIMITES.corpoChamada - 2000);
});

for (const l of LINGUAS) {
  const lingua = l[1];
  const t = textos(l);
  test(`${lingua}: cada valor passa pelas regras do servidor, diz o assunto e lê-se sem algarismos`, () => {
    const cheia = dados(LONGA, { ...leiturasMonza, resumo: { contactos: 1, penalizacoes: 1, saidas_pista: 3, voltas_apagadas: 0 } }, {}, lingua);
    for (const d of [dados(monza, leiturasMonza, {}, lingua), cheia, dados(com([volta(1, 80_000)]), VAZIAS, {}, lingua),
      dados(...variada(), {}, lingua), dados(...variada(true), {}, lingua)]) {
      const vs = valoresChamada(d, t);
      assert.ok(vs.length > 2 && vs.length <= LIMITES.valores);
      // Se dois textos fossem iguais, algum não dizia de que é o número.
      assert.equal(new Set(vs.map((v) => v.texto)).size, vs.length);
      assert.equal(new Set(vs.map((v) => v.ref)).size, vs.length);
      for (const v of vs) {
        assert.match(v.ref, REF);
        assert.ok(v.texto.length <= LIMITES.valorTexto && !/[{}[\]<>]|undefined|NaN|—/.test(v.texto), v.texto);
        // Antes do número (ou logo a seguir, numa contagem) está o nome da coisa.
        assert.match(v.texto, /^(?:\p{L}|\d+ \p{L}{3,})/u, v.texto);
        const quem = v.especialista;
        const f = verificarFrase({ fonte: `[[${v.ref}]].`, etiqueta: quem }, { valores: vs, participantes: quem ? [quem] : [], lingua });
        assert.equal(f?.texto, `${v.texto}.`, v.ref);
        assert.equal(f?.especialista, quem);
        assert.doesNotMatch(textoFalado(v.texto, lingua), /[\d%°/+]|(?<!\p{L})(?:km|kg|min|s|m)(?!\p{L})/u, `${v.texto} → ${textoFalado(v.texto, lingua)}`);
      }
    }
  });

  test(`${lingua}: a abertura passa inteira pelas regras, com cada facto que pode dizer`, () => {
    const equipas: Partial<LeiturasEquipa>[] = [
      {}, { resumo: { contactos: 3, penalizacoes: 0, saidas_pista: 0, voltas_apagadas: 0 } },
      { resumo: { contactos: 0, penalizacoes: 1, saidas_pista: 0, voltas_apagadas: 0 } },
      { equipa: [{ id: "sistemas", observacoes: 1, ditas: 1, ultima: [], importante: ["damage.front_wing"] }] }, leiturasMonza,
    ];
    const sessoes = [monza, com([volta(1, 80_000)]), com([volta(1, 80_000, { valida: false }), volta(2, 81_000, { valida: false })]), { ...monza, laps: monza.laps.map((v) => ({ ...v, corner_metrics: null })) }];
    const vistas = new Set<string>();
    for (const s of sessoes) {
      for (const e of equipas) {
        for (const mensagens of [[], [{ papel: "engenheiro" as const, texto: "x" }]]) {
          const c = montarConversa(dados(s, { ...VAZIAS, ...e }, { mensagens }, lingua), t)!;
          assert.ok(c.abertura.length <= LIMITES.abertura);
          const corta = cortador();
          const brutas = [...corta.juntar(c.abertura), ...corta.fim()];
          const ditas = brutas.map((b) => verificarFrase(b, { ...c, lingua }));
          assert.ok(ditas.every((f) => f !== null), `caiu uma frase: ${c.abertura}`);
          assert.equal(ditas.map((f) => f!.fonte).join(" "), c.abertura);
          assert.ok(ditas.length <= LIMITES.frasesPorResposta);
          assert.match(c.abertura, /\?$/);
          assert.equal((c.abertura.match(/\?/g) ?? []).length, 1, "uma só pergunta");
          const refs = c.abertura.match(/\[\[/g)?.length ?? 0;
          assert.ok(mensagens.length ? refs === 0 : refs >= 1 && refs <= 2, c.abertura);
          vistas.add(c.abertura);
        }
      }
    }
    assert.ok(vistas.size >= 8);
  });
}

test("o tempo perdido e ganho nas curvas diz sempre face a quê", () => {
  const REFERENCIA: Record<string, string> = { "pt-PT": "tua referência", "pt-BR": "sua referência", "es-ES": "tu referencia", "en-GB": "your reference" };
  const curvas = [200, 100, 0, -150].map((delta_ms, i) => ({ curva: i + 1, travagem_m: null, vmin_kmh: null, aceleracao_m: null, delta_ms }));
  const s = com([1, 2, 3, 4].map((n) => volta(n, 80_000 + n, { corner_metrics: curvas })));
  for (const l of LINGUAS) {
    const v = valoresChamada(dados(s, VAZIAS, {}, l[1]), textos(l)).filter((x) => /^curva_(\d+|pior|melhor)$|^curvas_/.test(x.ref));
    for (const r of ["curva_1", "curva_3", "curva_4", "curva_pior", "curva_melhor", "curvas_piores_somadas"]) assert.ok(v.some((x) => x.ref === r), `${l[1]}: falta ${r}`);
    for (const x of v) assert.ok(x.texto.includes(REFERENCIA[l[1]]), `${l[1]}: ${x.texto}`);
  }
});

test("a curva onde mais variou e o ritmo no jogo de pneus: os números do cartão da equipa, e o que não se sabe", () => {
  const d = dados(...variada());
  const v = de(valoresChamada(d, PT));
  assert.equal(v.curva_varia, "curva 3, onde mais variaste: o ponto onde travaste ou levantaste o pé mudou uns 20 m de uma volta para a outra");
  assert.equal(v.ritmo_jogo_pneus, "ritmo com médios, da volta 2 à 8: em geral, cada volta 0,058 s mais lenta do que a anterior");
  assert.match(notasChamada(d, []), /burning fuel makes the car faster, so they may have lost more, and traffic is not known/);
  assert.deepEqual(montarConversa(d, PT)?.participantes, ["performance", "pneus"]);
  assert.match(de(valoresChamada(dados(...variada(true)), PT)).curva_varia, /^curva 3, onde mais variaste: a velocidade mínima mudou uns 21 km\/h /);
  assert.doesNotMatch(notasChamada(dados(monza, leiturasMonza), []), /burning fuel/);
});

test("Monza: os valores são os medidos e as contas batem certo", () => {
  const d = dados(monza, leiturasMonza);
  const v = de(valoresChamada(d, PT));
  assert.equal(v.volta_13, "volta 13: 1:24,000");
  assert.equal(v.melhor_volta, "melhor volta: 1:24,000, na volta 13");
  assert.equal(v.volta_tipica, "volta típica: 1:26,500");
  assert.equal(v.melhor_face_tipica, "melhor volta face à típica: 2,500 s mais rápida");
  assert.equal(v.volta_12_face_melhor, "volta 12 face à melhor: 1,400 s mais lenta");
  assert.equal(v.desgaste_medios, "médios: 3,25% de desgaste por volta no pneu mais gasto, só 2 voltas medidas");
  assert.equal(v.desgaste_macios_face_medios, "macios face a médios: mais 2,25 pontos percentuais de desgaste por volta, com poucas voltas medidas");
  assert.equal(v.curva_8, "curva 8: perda de 0,120 s por volta face à tua referência");
  assert.equal(v.curvas_piores_somadas, "curvas 4, 8 e 11 somadas: perda de 0,250 s por volta face à tua referência");
  assert.equal(v.paragem, "paragem entre as voltas 10 e 11, de médios para macios");
  assert.equal(v.setup_asa_frente_mudou, "asa da frente: de 4 para 5 na volta 11");
  assert.equal(v.setup_asa_frente, "asa da frente, no último setup da sessão: 5");
  const c = montarConversa(d, PT)!;
  assert.deepEqual(c.participantes, ["performance", "diretor", "pneus"]);
  assert.equal(c.abertura, "Olá. A tua melhor foi a [[volta_13]]. Tiveste [[penalizacoes]]. Tenho comigo quem olhou para o ritmo, as regras e os pneus. Por onde queres começar?");
});

test("setores: o melhor de cada um, o típico e onde a melhor volta ainda ganha", () => {
  const s = com([
    volta(1, 90_000, { s1_ms: 30_000, s2_ms: 30_500, s3_ms: 29_500 }), volta(2, 90_300, { s1_ms: 29_800, s2_ms: 30_600, s3_ms: 29_900 }),
    volta(3, 90_600, { s1_ms: 30_300, s2_ms: 30_100, s3_ms: 30_200 }), volta(4, 88_000, { valida: false, s1_ms: 28_000, s2_ms: 30_000, s3_ms: 30_000 }),
  ]);
  const v = de(valoresChamada(dados(s), PT));
  assert.equal(v.setor_1_melhor, "o teu melhor setor 1: 29,800 s, na volta 2", "a volta que não contou não entra");
  assert.equal(v.setor_1_tipico, "setor 1 numa volta típica: 30,000 s");
  assert.equal(v.setor_1_tipico_face_melhor, "setor 1 típico face ao teu melhor: 0,200 s mais lento");
  assert.equal(v.setor_2_na_melhor_volta, "setor 2 da melhor volta face ao teu melhor setor 2: 0,400 s mais lento");
  assert.equal(v.setor_3_na_melhor_volta, "setor 3 da melhor volta: é o teu melhor setor 3");
  assert.equal(v.setor_a_ganhar, "onde a melhor volta tem mais a ganhar: setor 2, 0,400 s");
  assert.equal(v.setores_somados, "os teus melhores setores somados: 1:29,400");
  assert.equal(v.setores_somados_face_melhor, "melhores setores somados face à melhor volta: 0,600 s mais rápidos");
  assert.equal(v.volta_4, "volta 4: 1:28,000, que não contou");
});

test("volta ideal: a da grelha da página, e então a soma dos setores não aparece", () => {
  const s = com([
    volta(1, 60_000, { microsetores_ms: [20_000, 20_000, 20_000], s1_ms: 20_000, s2_ms: 20_000, s3_ms: 20_000 }),
    volta(2, 60_200, { microsetores_ms: [19_700, 20_500, 20_000], s1_ms: 19_700, s2_ms: 20_500, s3_ms: 20_000 }),
  ]);
  const v = de(valoresChamada(dados(s), PT));
  assert.equal(v.volta_ideal, "volta ideal, com os teus melhores bocados de pista: 0:59,700");
  assert.equal(v.ideal_face_melhor, "volta ideal face à melhor: 0,300 s mais rápida");
  assert.equal(v.setores_somados, undefined);
});

test("poucas voltas: di-lo, e não há 'volta típica' com uma ou duas", () => {
  const c = (delta_ms: number) => [{ curva: 4, travagem_m: 1, vmin_kmh: 100, aceleracao_m: 2, delta_ms }];
  const v = de(valoresChamada(dados(com([volta(1, 80_000, { corner_metrics: c(50) }), volta(2, 80_100, { corner_metrics: c(150) })])), PT));
  assert.equal(v.curva_4, "curva 4: perda de 0,100 s por volta face à tua referência, só 2 voltas medidas");
  for (const r of ["volta_tipica", "melhor_face_tipica", "curva_pior", "curva_4_minima_face_tipica", "setor_1_tipico", "segunda_metade_face_primeira"]) assert.equal(v[r], undefined, r);
  assert.equal(de(valoresChamada(dados(com([volta(1, 80_000, { corner_metrics: c(50) })])), PT)).curva_4, "curva 4: perda de 0,050 s por volta face à tua referência, só 1 volta medida");
});

test("ritmo por pneu: só com voltas que cheguem de cada um", () => {
  const laps = [80_000, 80_200, 80_400, 81_000, 81_100, 81_500].map((ms, i) => volta(i + 1, ms));
  const consumo = laps.map((v, i) => ({ numero: v.numero, combustivel_kg: null, desgaste_pct: null, composto: i < 3 ? 16 : 18 }));
  const v = de(valoresChamada(dados(com(laps), { ...VAZIAS, consumo }), PT));
  assert.equal(v.ritmo_macios, "volta típica com macios: 1:20,200");
  assert.equal(v.ritmo_macios_face_duros, "volta típica com macios face a duros: 0,900 s mais rápida");
  assert.equal(v.segunda_metade_face_primeira, "segunda metade da sessão face à primeira: volta típica 0,900 s mais lenta");
  const poucas = de(valoresChamada(dados(com(laps.slice(0, 5)), { ...VAZIAS, consumo: consumo.slice(0, 5) }), PT));
  assert.equal(poucas.ritmo_macios, undefined);
});

test("nenhum ponto de travagem, nem os que estão certos nem os suspeitos", () => {
  for (const l of LINGUAS) {
    const c = montarConversa(dados(monza, leiturasMonza, {}, l[1]), textos(l))!;
    // A travagem da curva 1 na melhor volta (960 m) está mal medida de propósito; a da 4 (2027 m) não.
    for (const x of c.valores) assert.doesNotMatch(x.texto, /\b(?:960|2027)\b/, x.ref);
    assert.doesNotMatch(c.notas, /\b(?:960|2027)\b/);
  }
});

test("volta anulada: onde, e o ganho de uma volta que não contou não se dá", () => {
  const m = [{ curva: 1, travagem_m: 500, vmin_kmh: 80, aceleracao_m: 700, delta_ms: -300 }, { curva: 2, travagem_m: 1500, vmin_kmh: 80, aceleracao_m: 1700, delta_ms: 200 }];
  const v = de(valoresChamada(dados(com([
    volta(1, 80_000, { corner_metrics: m }), volta(2, 79_000, { valida: false, anulada_m: 1600, corner_metrics: m }),
    volta(3, 79_500, { valida: false, anulada_m: 3140 }), volta(4, null, { valida: false, anulada_m: 0 }),
  ])), PT));
  assert.equal(v.volta_2_anulada, "volta 2: anulada perto da curva 2");
  assert.equal(v.volta_3_anulada, "volta 3: anulada aos 3,1 km");
  assert.equal(v.volta_4_anulada, "volta 4: já começou anulada");
  assert.equal(v.volta_4, undefined, "sem tempo não há valor");
  assert.equal(v.volta_2_perdeu, "volta 2, onde perdeste mais tempo face à tua referência: curva 2, 0,200 s");
  assert.equal(v.volta_2_ganhou, undefined);
  assert.equal(v.volta_1_ganhou, "volta 1, onde ganhaste mais tempo face à tua referência: curva 1, 0,300 s");
});

test("mais de 200 voltas: o total, a melhor e a típica contam com todas, como na página", () => {
  const laps = Array.from({ length: 240 }, (_, i) => volta(i + 1, i === 229 ? 100_000 : i < 100 ? 105_000 : 103_000));
  const d = dados(com(laps, { jogo: "iracing" }));
  const v = de(valoresChamada(d, PT));
  assert.equal(v.voltas, "240 voltas gravadas nesta sessão");
  assert.equal(v.melhor_volta, "melhor volta: 1:40,000, na volta 230");
  assert.equal(v.volta_tipica, "volta típica: 1:43,000");
  assert.match(montarConversa(d, PT)!.abertura, /\[\[volta_230\]\]/);
});

test("uma corrida longa: até 250 valores e 64 KB, e o mais importante nunca fica de fora", () => {
  const d = dados(LONGA, leiturasMonza, { mensagens: Array.from({ length: 100 }, (_, i) => ({ papel: "piloto" as const, texto: `fala ${i} ${"ção ".repeat(240)}` })) });
  const c = montarConversa(d, PT)!;
  assert.equal(valoresChamada(d, PT).length, MAX_VALORES);
  assert.ok(new TextEncoder().encode(JSON.stringify(c)).length < LIMITES.corpoChamada);
  const v = de(c.valores);
  for (const r of ["volta_1", "melhor_volta", "volta_tipica", "curva_pior", "desgaste_medios", "setor_1_melhor", "curva_27"]) assert.ok(v[r], r);
  assert.ok(c.notas.length <= LIMITES.notas);
  assert.match(c.notas, /fala 99 /, "a última fala está lá");
  assert.doesNotMatch(c.notas, /fala 0 /);
  // Se nem o corpo couber, saem os menos importantes.
  const comprida = dados(LONGA, leiturasMonza);
  assert.ok(valoresChamada(comprida, { ...PT, valores: { ...PT.valores, volta_dif: `${"€".repeat(100)} {volta} {s}` } }).length <= MAX_VALORES);
});

test("participantes: só quem tem importante a dizer, um por voz", () => {
  const facto = (especialista: IdEspecialista, importancia: 1 | 2 | 3) => ({ especialista, chave: "assinalou" as const, valores: { frase: especialista }, medidas: null, importancia });
  const valores = ESPECIALISTAS.map((e) => ({ ref: e, texto: e, especialista: e }));
  const escolher = (fs: ReturnType<typeof facto>[], vs: ValorConversa[] = valores) => escolherParticipantes({ factos: fs, semNada: [], semDados: [] }, vs);
  assert.deepEqual(escolher([]), []);
  assert.deepEqual(escolher([facto("meteorologia", 1), facto("setup", 1)]), [], "pouco importante não entra");
  assert.deepEqual(escolher([facto("pneus", 2), facto("energia", 3)]), ["energia"], "a mesma voz: o mais importante");
  assert.deepEqual(escolher([facto("spotter", 2), facto("estratega", 3), facto("setup", 2), facto("pneus", 2)]), ["estratega", "pneus", "setup"]);
  assert.deepEqual(escolher([facto("pneus", 3)], []), [], "sem valores não teria o que dizer");
  for (const s of [monza, LONGA]) {
    const c = montarConversa(dados(s, leiturasMonza), PT)!;
    assert.ok(c.participantes.length <= 3);
    assert.equal(new Set(c.participantes.map((p) => GRUPO_VOZ[p])).size, c.participantes.length);
  }
});

test("sem nada medido não há conversa", () => {
  assert.equal(montarConversa(dados(com([])), PT), null);
  assert.equal(montarConversa(dados(com([volta(1, null), volta(2, null, { valida: false })])), PT), null);
  assert.equal(montarConversa(dados(com([volta(1, null)]), VAZIAS, { decisoes: [{ tipo: "nota", texto: "travar mais cedo" }] }), PT), null);
  assert.ok(montarConversa(dados(com([volta(1, 80_000, { valida: false })])), PT));
});

test("o que já se combinou: um valor se couber, e nunca um texto que se passe por outra coisa", () => {
  const anterior = (texto: string, condicoes: unknown = null) => ({ tipo: "setup", texto, created_at: "2026-01-01T00:00:00Z", condicoes });
  const s = com([volta(1, 80_000)]);
  const d = dados(s, VAZIAS, {
    decisoes: [{ tipo: "setup", texto: "Asa da frente a 25." }, { tipo: "nota", texto: "ver [[volta_1]] <Pneus>já</Pneus>" }, { tipo: "nota", texto: "x".repeat(200) }],
    contexto: { anteriores: [anterior("travar antes na curva 2"), anterior("curva 9 em terceira", { curvas: "oficiais" })] } as DadosConversa["contexto"],
  });
  const valores = valoresChamada(d, PT);
  assert.deepEqual(valores.filter((v) => v.ref.startsWith("combinado")).map((v) => v.texto).slice(0, 2), [
    "combinado neste debrief: Asa da frente a 25", "combinado num debrief anterior: travar antes na curva 2",
  ]);
  const notas = notasChamada(d, valores);
  assert.doesNotMatch(notas, /[[\]<>]/);
  assert.match(notas, /Already agreed in this debrief \(do not register again\):\n- Asa da frente a 25\.\n- ver volta_1/);
  assert.match(notas, new RegExp("x".repeat(200)), "a que não cabe num valor fica nas notas");
});

test("notas: o que não ficou medido e a conversa até aqui, com quem falou", () => {
  const d = dados(monza, leiturasMonza, {
    mensagens: [
      { papel: "engenheiro", texto: "Resumo." }, { papel: "piloto", texto: "o carro\nfoge  de frente" },
      { papel: "engenheiro", texto: "Vi desgaste.", origem: "voz", especialista: "pneus" },
    ],
  });
  const n = notasChamada(d, valoresChamada(d, PT));
  assert.match(n, /Track: Monza\./);
  assert.match(n, /never give their cause/);
  assert.match(n, /\nYou: Resumo\.\nDriver: o carro foge de frente\ntyres specialist: Vi desgaste\.$/);
  const sem = dados(com([volta(1, 80_000)], { jogo: "acc" }));
  assert.match(notasChamada(sem, []), /No data recorded in this session: spotter, sporting director, tyres/);
  assert.match(notasChamada(sem, []), /tyre temperatures[^\n]* Say it was not measured/);
  // Com os extras da volta os pneus e os travões estão no separador Carro: não se diz que não foram medidos.
  for (const extras of [true, undefined]) {
    const x = notasChamada(dados(com([volta(1, 80_000)], { jogo: "acc" }), { ...VAZIAS, extras }), []);
    assert.match(x, /tyre temperatures[^\n]* never that it was not measured/);
    assert.doesNotMatch(x, /No data recorded in this session: [^\n]*tyres/);
    assert.equal(/on the Car tab/.test(x), extras === true);
  }
  // Uma sessão recente sem extras: podem ainda estar no PC. Nem "não medido", nem a promessa de que chegam.
  const aEspera = notasChamada(dados(com([volta(1, 80_000)], { jogo: "f1-25" }), { ...VAZIAS, extras: undefined }, { contexto: { aChegar: true } as DadosConversa["contexto"] }), []);
  assert.match(aEspera, /tyre temperatures[^\n]* do not have it here yet, never that it was not measured, nor that it will come[^\n]*driver's PC/);
  assert.doesNotMatch(aEspera, /Say it was not measured|No data recorded in this session: [^\n]*tyres/);
  assert.match(notasChamada(sem, []), /count the corners the app found/);
  assert.doesNotMatch(notasChamada(sem, []), /debrief so far/);
  // Um "f1" de antes de a app guardar a categoria pode ter sido de F2: não se dá um carro como certo.
  assert.match(notasChamada(dados(com([volta(1, 80_000)], { jogo: "f1-25", carro: "f1" })), []), /category not recorded/);
});

test("a abertura de quem já falou desta sessão não repete o começo", () => {
  const d = dados(monza, leiturasMonza);
  const vs = valoresChamada(d, PT);
  assert.equal(aberturaChamada(vs, ["pneus"], d.contexto.equipa, PT, true), "Olá outra vez. Seguimos de onde ficámos. O que queres ver agora?");
  assert.equal(aberturaChamada(vs, [], d.contexto.equipa, PT), "Olá. A tua melhor foi a [[volta_13]]. Tiveste [[penalizacoes]]. Como sentiste o carro?");
});

test("os textos ao piloto dizem 'conversa', nunca 'chamada'", () => {
  for (const l of LINGUAS) assert.doesNotMatch(JSON.stringify(dicionario(l[0]).conta.sessoes.conversaDados), /chamada|llamada|\bcall|\bligar|desligar/i, l[1]);
});
