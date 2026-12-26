// Todos os números são SINTÉTICOS: a corrida de Monza de equipa-exemplo.json e voltas inventadas aqui.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ESPECIALISTAS as DO_SERVIDOR, GRUPO_VOZ as GRUPO_SERVIDOR, LIMITES, REF } from "../../../supabase/functions/_shared/chamada-tipos.ts";
import { cortador, verificarFrase } from "../../../supabase/functions/_shared/chamada-regras.ts";
import { textoFalado } from "../../../supabase/functions/voz/falado.ts";
import {
  aberturaChamada, type DadosConversa, escolherParticipantes, GRUPO_VOZ, MAX_ABERTURA, MAX_CORPO, MAX_NOTAS, MAX_PARTICIPANTES, MAX_TEXTO_VALOR, MAX_VALORES,
  montarConversa, notasChamada, setorDito, tempoDito, type TextosConversa, valoresChamada, type ValorConversa,
} from "./chamada-valores.ts";
import type { LinguaConversa } from "./conversa-tipos.ts";
import { diferencasNaCurva, passagensComparaveis } from "./curva-ganhar.ts";
import type { SessaoDebrief, VoltaDebrief } from "./debrief.ts";
import { corridaExemplo, dicionario, frases, leiturasExemplo, leiturasMonza, monza } from "./equipa-exemplo.ts";
import { type Facto, factosEquipa, type LeiturasEquipa, voltasLimpas } from "./equipa-factos.ts";
import { ESPECIALISTAS, type IdEspecialista } from "./equipa-sessao.ts";
import { planoSessao } from "./prioridades.ts";
import { diferencaDita, medidaDita } from "./tempos.ts";

const LINGUAS: [string, LinguaConversa, "," | "."][] = [["pt", "pt-PT", ","], ["br", "pt-BR", ","], ["es", "es-ES", ","], ["en", "en-GB", "."]];
const textos = ([caminho, lingua, sep]: (typeof LINGUAS)[number]): TextosConversa => {
  const d = dicionario(caminho);
  return {
    ...d.conta.sessoes.conversaDados, factos: d.conta.sessoes.equipa.factos, compostos: { ...d.conta.estilo.compostos, ...d.conta.sessoes.equipa.compostos },
    campos: d.biblioteca.nomesValores, lingua, sep,
  };
};
const PT = textos(LINGUAS[0]);
const VAZIAS: LeiturasEquipa = { equipa: null, resumo: null, consumo: [], setups: [], extras: false };
function dados(sessao: SessaoDebrief, leituras: LeiturasEquipa = VAZIAS, mais: Partial<DadosConversa> = {}, lingua: string = "pt-PT", retas?: Facto[]): DadosConversa {
  const equipa = factosEquipa({ jogo: sessao.jogo, tipo_sessao: sessao.tipo_sessao, condicoes: sessao.condicoes, voltas: sessao.laps, frases: frases(lingua), retas, ...leituras });
  return {
    sessao, mensagens: [], decisoes: [], ...mais,
    contexto: { contexto: "", equipa, pista: "Monza", voltas: sessao.laps, leituras, anteriores: [], programas: "", aChegar: false,
      plano: planoSessao({ ...sessao, voltas: sessao.laps, leituras, factos: equipa.factos }), ...mais.contexto },
  };
}
const volta = (numero: number, tempo_ms: number | null, mais: Partial<VoltaDebrief> = {}): VoltaDebrief =>
  ({ numero, tempo_ms, valida: true, s1_ms: null, s2_ms: null, s3_ms: null, microsetores_ms: null, corner_metrics: null, ...mais });
const com = (laps: VoltaDebrief[], mais: Partial<SessaoDebrief> = {}): SessaoDebrief => ({ ...monza, condicoes: null, ...mais, laps });
const de = (vs: ValorConversa[]) => Object.fromEntries(vs.map((v) => [v.ref, v.texto]));

/** Uma corrida de 70 voltas numa pista de 27 curvas, com tudo medido: muito mais do que cabe. A primeira
 *  volta não tem com que se comparar, como na app. */
const LONGA = com(Array.from({ length: 70 }, (_, i) => volta(i + 1, 90_000 + ((i * 37) % 900), {
  valida: i % 9 !== 4, anulada_m: i % 9 === 4 ? 1500 : null, s1_ms: 30_000 + i, s2_ms: 30_000 + ((i * 7) % 90), s3_ms: 30_000 + ((i * 11) % 70),
  corner_metrics: Array.from({ length: 27 }, (_, c) => ({ curva: c + 1, travagem_m: 100 * c + 40, vmin_kmh: 90 + c + (i % 7), aceleracao_m: 100 * c + 90 + (i % 23), delta_ms: i === 0 ? null : ((i * 13 + c * 29) % 300) - 120 })),
})));

/** O que os ficheiros das voltas dão: numa reta entre curvas (`meta` 0) ou na da meta (1). */
const retas = (meta: 0 | 1): Facto[] => ([["reta_gasta", { pct: 42 }], ["reta_tempo", { ms: 70 }], ["reta_vazia", { n: 5, total: 7 }]] as const)
  .map(([chave, v]) => ({ especialista: "energia", chave, valores: { de: 2, ate: 3, meta, ...v }, medidas: 7, importancia: 2 }));
/** A corrida longa com os dados do carro em todas as voltas: uma paragem de 14 em 14. */
const CARRO_LONGA: LeiturasEquipa = {
  ...leiturasMonza, extras: true,
  linhasCarro: LONGA.laps.map(({ numero }) => ({ numero, carro: leiturasExemplo.linhasCarro![(numero - 1) % 14].carro })),
};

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

/** Passagens inventadas pela curva 4: [perda em ms, velocidade mínima, travagem, acelerador]. */
type Passagem = [number, number | null, number | null, number | null];
const passagens = (ps: Passagem[]) => ps.map(([delta_ms, vmin_kmh, travagem_m, aceleracao_m]) => ({ curva: 4, delta_ms, vmin_kmh, travagem_m, aceleracao_m }));
/** `n` passagens iguais, só com a perda a mudar 1 ms, para se saber em que grupo cai cada uma. */
const iguais = (n: number, p: Passagem): Passagem[] => Array.from({ length: n }, (_, i) => [p[0] + i, p[1], p[2], p[3]]);
const OFICIAL = { jogo: "f1-25", condicoes: { inicio: "seco", curvas: "oficiais" } };
/** Voltas limpas com essas passagens, todas medidas contra a primeira, que é a mais rápida. */
const comPassagens = (ps: Passagem[], mais: Partial<SessaoDebrief> = OFICIAL) =>
  com([volta(1, 90_000, { corner_metrics: [{ curva: 4, delta_ms: null, vmin_kmh: null, travagem_m: null, aceleracao_m: null }] }),
    ...passagens(ps).map((m, i) => volta(i + 2, 90_010 + 10 * i, { corner_metrics: [m] }))], mais);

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
      dados(...variada(), {}, lingua), dados(...variada(true), {}, lingua),
      dados(corridaExemplo, leiturasExemplo, {}, lingua, retas(0)), dados(corridaExemplo, { ...leiturasExemplo, resumo: { contactos: 0, penalizacoes: 1, saidas_pista: 0, voltas_apagadas: 0 } }, {}, lingua, retas(1)),
      dados(LONGA, CARRO_LONGA, {}, lingua)]) {
      const vs = valoresChamada(d, t);
      assert.ok(vs.length > 2 && vs.length <= LIMITES.valores);
      // Se dois textos fossem iguais, algum não dizia de que é o número.
      assert.equal(new Set(vs.map((v) => v.texto)).size, vs.length);
      assert.equal(new Set(vs.map((v) => v.ref)).size, vs.length);
      for (const v of vs) {
        assert.match(v.ref, REF);
        assert.ok(v.texto.length <= LIMITES.valorTexto && !/[{}[\]<>()"“”]|: |undefined|NaN|null|—|\s{2}|[.!?…]{2}/.test(v.texto), v.texto);
        // Um facto é uma frase inteira; um nome entra a meio de uma ("19 kg de combustível" começa pelo número).
        const nome = v.ref.endsWith("_nome");
        assert.match(v.texto, nome ? /^[\p{Ll}\d].*[\p{L}\d]$/u : /^[¿¡]?\p{Lu}.*[.!?]$/u, v.ref);
        const quem = v.especialista;
        const ditas = verificarFrase({ fonte: `[[${v.ref}]].`, etiqueta: quem }, { valores: vs, participantes: quem ? [quem] : [], lingua });
        assert.deepEqual(ditas.map((f) => [f.texto, f.especialista]), [[nome ? `${v.texto}.` : v.texto, quem]], v.ref);
        assert.doesNotMatch(textoFalado(v.texto, lingua), /[\d%°/+]|(?<![\p{L}'])(?:km|kg|min|s|m|MJ)(?!\p{L})/u, `${v.texto} → ${textoFalado(v.texto, lingua)}`);
      }
    }
  });

  test(`${lingua}: nenhuma frase passa dos 160 caracteres, mesmo com os números e os nomes mais compridos`, () => {
    const maior = (xs: string[]) => xs.reduce((a, x) => (x.length > a.length ? x : a), "");
    const composto = maior(Object.values(t.compostos)).toLowerCase();
    const poucas = maior([t.valores.poucas.replace("{n}", "2"), t.valores.poucas_1.replace("{n}", "1"), t.valores.com_poucas]);
    const x3 = "10.5".replace(".", t.sep);
    const base: Record<string, string> = {
      volta: "240", curva: "27", setor: "3", n: "240", tempo: `1:31${t.sep}4`, s: x3, m: "120", v: "120", km: "13.4", pct: x3, pa: x3, pb: x3, kg: x3, c: "55", min: "60",
      de: "240", ate: "241", antes: "240", para: "22.5 psi", x: "22.5 psi", curvas: "25, 26, 27", composto, poucas, campo: maior(Object.values(t.setup)), texto: "x".repeat(110), frase: "x",
      p: "6", voltas: [101, 120, 140, 160, 180, 200].join(", ") + " e 1", fe: x3, tr: x3, rep: x3, dif: "100",
    };
    const ganhar = Object.entries(t.valores).filter(([k]) => k.startsWith("ganhar_")).map(([, v]) => v.replace("{x}", "120"));
    for (const [chave, modelo] of Object.entries(t.valores)) {
      const [a, b] = chave.startsWith("curva_ganhar") ? [maior(ganhar), maior(ganhar)]
        : chave === "corrida_incidentes" ? ["inc_contactos", "inc_penalizacoes"].map((k) => t.valores[k].replace("{n}", "240")) : [composto, composto];
      const texto = modelo.replace(/\{(\w+)\}/g, (_, k: string) => {
        const p = { ...base, a, b }[k];
        assert.ok(p !== undefined, `${chave}: falta {${k}}`);
        return p;
      });
      assert.ok(texto.length <= MAX_TEXTO_VALOR, `${chave} (${texto.length}): ${texto}`);
    }
    // O que a app assinalou, nas palavras dela: a mais comprida passa dos 160 e ficam as primeiras frases, inteiras.
    const voz = frases(lingua);
    const id = Object.keys(voz).reduce((x, k) => (voz[k].length > voz[x].length ? k : x));
    assert.ok(voz[id].length > MAX_TEXTO_VALOR);
    const equipa = [{ id: "setup" as const, observacoes: 1, ditas: 1, ultima: [], importante: [id] }];
    const dito = de(valoresChamada(dados(monza, { ...VAZIAS, equipa }, {}, lingua), t)).assinalou_setup;
    assert.ok(voz[id].startsWith(dito) && dito.length > 20, dito);
  });

  test(`${lingua}: cada campo do setup diz-se com artigo e em minúsculas`, () => {
    const setup = (leiturasMonza.setups ?? [])[0].setup as Record<string, unknown>;
    const campos = Object.entries(setup).flatMap(([k, v]) => (v && typeof v === "object" ? Object.keys(v).map((x) => `${k}.${x}`) : [k]));
    for (const c of campos) if (c !== "combustivel") assert.match(t.setup[c] ?? "", /^\p{Ll}+ /u, c);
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
          const ditas = brutas.flatMap((b) => verificarFrase(b, { ...c, lingua }));
          assert.equal(ditas.map((f) => f.fonte).join(" "), c.abertura.replaceAll("]].", "]]"), "caiu uma frase");
          assert.ok(ditas.length <= LIMITES.frasesPorResposta);
          assert.match(c.abertura, /\?$/);
          assert.equal((c.abertura.match(/\?/g) ?? []).length, 1, "uma só pergunta");
          // "Por aí" é a curva que se acabou de ouvir: nada se mete entre as duas.
          assert.equal(c.abertura.endsWith(t.abertura.por_ai), c.abertura.endsWith(`[[onde_ganhar]]. ${t.abertura.por_ai}`), c.abertura);
          assert.equal(c.abertura.endsWith(t.abertura.por_ai), c.valores.some((v) => v.ref === "onde_ganhar"));
          const refs = c.abertura.match(/\[\[/g)?.length ?? 0;
          assert.ok(mensagens.length ? refs <= 1 : refs >= 1 && refs <= 2, c.abertura);
          vistas.add(c.abertura);
        }
      }
    }
    assert.ok(vistas.size >= 8);
  });
}

test("arredondar para o ouvido: à décima, com a passagem do minuto, e a diferença nula não se diz", () => {
  assert.deepEqual([91_449, 91_450, 59_960, 59_940, 119_960, 84_000].map((ms) => tempoDito(ms, ",")), ["1:31,4", "1:31,5", "1:00,0", "0:59,9", "2:00,0", "1:24,0"]);
  assert.deepEqual([29_849, 59_940, 59_960, 65_300].map((ms) => setorDito(ms, ".")), ["29.8 s", "59.9 s", "1:00.0", "1:05.3"]);
  assert.deepEqual([1_449, -240, 95, 94, 58, 6, 4, 0, -4].map((ms) => diferencaDita(ms, ",")), ["1,4", "0,2", "0,1", "0,09", "0,06", "0,01", null, null, null]);
  assert.deepEqual([3.25, 2, 2.96, 0.04, 0.004, 0.0004, 0].map((x) => medidaDita(x, ",")), ["3,3", "2", "3", "0,04", "0,004", null, null]);
  const v = de(valoresChamada(dados(com([volta(1, 80_000), volta(2, 80_004), volta(3, 80_300)])), PT));
  assert.equal(v.volta_2_face_melhor, undefined, "4 ms não se dizem");
  assert.equal(v.melhor_face_tipica, undefined);
  assert.equal(v.volta_3_face_melhor, "A volta 3 foi 0,3 s mais lenta do que a tua melhor.");
  // Ouvem-se os dois tempos: a diferença é a que se tira deles (aqui os medidos diferem 0,68 s e 0,04 s).
  const x = de(valoresChamada(dados(com([volta(1, 80_060), volta(2, 80_740), volta(3, 80_740), volta(4, 80_740), volta(5, 80_100)])), PT));
  assert.deepEqual([x.melhor_volta, x.volta_tipica, x.melhor_face_tipica], [
    "O teu melhor tempo foi 1:20,1, na volta 1.", "Numa volta típica fazes 1:20,7.", "A tua melhor volta foi 0,6 s mais rápida do que a tua volta típica.",
  ]);
  assert.equal(x.volta_2_face_melhor, "A volta 2 foi 0,6 s mais lenta do que a tua melhor.");
  assert.equal(x.volta_5_face_melhor, undefined, "os dois dizem-se 1:20,1");
});

test("as passagens mais rápidas face às outras: o terço, com três ou mais de cada lado", () => {
  const de2 = (rapidas: number, outras: number) => diferencasNaCurva(passagens([...iguais(rapidas, [0, 110, null, 200]), ...iguais(outras, [200, 100, null, 220])]), true);
  const DUAS = [{ em: "vmin", x: 10 }, { em: "fundo", x: -20 }];
  assert.deepEqual(de2(2, 3), [], "cinco não chegam");
  assert.deepEqual(de2(3, 3), DUAS);
  assert.deepEqual(de2(3, 6), DUAS, "nove: as três melhores e as outras seis");
  assert.deepEqual(de2(4, 8), DUAS, "doze: as quatro melhores");
  // Com doze, a quarta já é das rápidas: se só três fossem, a mediana das outras não mudava.
  assert.deepEqual(diferencasNaCurva(passagens([...iguais(2, [0, 110, null, null]), ...iguais(2, [10, 120, null, null]), ...iguais(8, [200, 100, null, null])]), true), [{ em: "vmin", x: 15 }]);
  // Tempos quase iguais: não há passagens mais rápidas. 30 ms é o mínimo.
  const perto = (ms: number) => diferencasNaCurva(passagens([...iguais(3, [0, 110, null, null]), ...iguais(3, [ms, 100, null, null])]), true).length;
  assert.deepEqual([perto(29), perto(30)], [0, 1]);
  // Uma medida que falta em quase todas não se compara.
  assert.deepEqual(diferencasNaCurva(passagens([...iguais(2, [0, 110, null, null]), [5, null, null, null], ...iguais(3, [200, 100, null, null])]), true), []);
});

test("as passagens mais rápidas: só o que se nota, sem as travagens duvidosas", () => {
  const uma = (a: Passagem, b: Passagem, comTravagem = true) => diferencasNaCurva(passagens([...iguais(3, a), ...iguais(3, b)]), comTravagem);
  assert.deepEqual(uma([0, 101, 500, 204], [200, 100, 504, 200]), [], "1 km/h e 4 m são ruído");
  assert.deepEqual(uma([0, 102, 505, 195], [200, 100, 500, 200]), [{ em: "vmin", x: 2 }, { em: "fundo", x: -5 }, { em: "trava", x: 5 }]);
  assert.deepEqual(uma([0, 100, 505, null], [200, 100, 500, null], false), [], "sem os números oficiais a travagem não serve");
  assert.deepEqual(uma([0, 100, 560, null], [200, 100, 500, null]), [{ em: "trava", x: 60 }]);
  assert.deepEqual(uma([0, 100, 561, null], [200, 100, 500, null]), [], "mais de 60 m é outra travagem");
  // Uma leitura a centenas de metros das outras não conta: sem ela só ficam duas das mais rápidas.
  const ma = passagens([[0, 100, 510, 700], [1, 100, 510, 700], [2, 100, 900, 700], ...iguais(5, [200, 100, 500, 700])]);
  assert.deepEqual(diferencasNaCurva(ma, true), []);
});

test("onde costumas perder mais e o que fazes de diferente quando passas mais depressa", () => {
  const ps: Passagem[] = [...iguais(3, [50, 105, 508, 191]), ...iguais(4, [250, 100, 500, 200])];
  const v = de(valoresChamada(dados(comPassagens(ps)), PT));
  assert.equal(v.onde_ganhar, "Onde costumas perder mais é na curva 4, 0,3 s por volta.");
  assert.equal(v.curva_4_ganhar, "Quando a curva 4 te sai melhor, levas mais 5 km/h no ponto mais lento e vais a fundo 9 m mais cedo.", "duas no máximo");
  assert.equal(v.curva_4_nome, "curva 4");
  assert.deepEqual(valoresChamada(dados(comPassagens(ps)), PT).slice(0, 2).map((x) => [x.ref, x.especialista]), [["onde_ganhar", "performance"], ["curva_4_ganhar", "performance"]]);
  // Só a travagem difere: diz-se quantos metros, nunca o sítio, e só com os números oficiais.
  const so: Passagem[] = [...iguais(3, [50, 100, 508, 200]), ...iguais(4, [250, 100, 500, 200])];
  assert.equal(de(valoresChamada(dados(comPassagens(so)), PT)).curva_4_ganhar, "Quando a curva 4 te sai melhor, travas ou levantas o pé 8 m mais tarde.");
  assert.equal(de(valoresChamada(dados(comPassagens(so, { jogo: "f1-25", condicoes: { inicio: "seco" } })), PT)).curva_4_ganhar, undefined);
  // A melhor volta face à típica dava, da mesma curva, um segundo número que parecia desmentir este.
  const comMelhor = (qs: Passagem[]) => {
    const s = comPassagens(qs);
    s.laps[0].corner_metrics = [{ curva: 4, delta_ms: null, vmin_kmh: 112, travagem_m: null, aceleracao_m: 180 }];
    return de(valoresChamada(dados(s), PT));
  };
  const perde = comMelhor(ps);
  assert.equal(perde.curva_4_minima, "Na tua melhor volta ias a 112 km/h no ponto mais lento da curva 4.");
  assert.ok(perde.curva_4_ganhar && !perde.curva_4_minima_face_tipica && !perde.curva_4_acelerador);
  // Onde não se costuma perder não há o que ganhar, e então a melhor volta já se compara.
  const ganha = comMelhor(ps.map(([d, ...r]) => [d - 300, ...r]));
  assert.ok(ganha.curva_4_minima_face_tipica && ganha.curva_4_acelerador);
  assert.equal(ganha.onde_ganhar, undefined);
  assert.equal(ganha.curva_4_ganhar, undefined);
  assert.equal(ganha.curva_melhor, "É na curva 4 que andas melhor, costumas ganhar lá 0,05 s à tua melhor volta.");
});

test("como ganhar: só com algo que costume dar tempo, e o que puxa para o outro lado diz-se com 'mas'", () => {
  // As mais rápidas face às outras: mais ou menos velocidade, acelerador e travagem mais tarde ou mais cedo.
  const ganhar = (vmin: number, fundo: number, trava: number, l = LINGUAS[0]) =>
    de(valoresChamada(dados(comPassagens([...iguais(3, [50, 100 + vmin, 500 + trava, 200 + fundo]), ...iguais(4, [250, 100, 500, 200])]), VAZIAS, {}, l[1]), textos(l))).curva_4_ganhar;
  const casos: [vmin: number, fundo: number, trava: number, dito: string | undefined][] = [
    [5, -9, 0, "levas mais 5 km/h no ponto mais lento e vais a fundo 9 m mais cedo"],
    [5, 9, 0, "levas mais 5 km/h no ponto mais lento, mas vais a fundo 9 m mais tarde"],
    [-3, -9, 0, "levas menos 3 km/h no ponto mais lento, mas vais a fundo 9 m mais cedo"],
    [-3, 9, 0, undefined], [-3, 0, 0, undefined], [0, 9, 0, undefined], [0, 0, -8, undefined], [-3, 9, -8, undefined],
    [0, -9, -8, "vais a fundo 9 m mais cedo, mas travas ou levantas o pé 8 m mais cedo"],
    [-3, 0, 8, "levas menos 3 km/h no ponto mais lento, mas travas ou levantas o pé 8 m mais tarde"],
    // Com três, as duas que mais contam, sem deixar de fora a que ajuda.
    [5, -9, -8, "levas mais 5 km/h no ponto mais lento e vais a fundo 9 m mais cedo"],
    [-3, 9, 8, "levas menos 3 km/h no ponto mais lento, mas travas ou levantas o pé 8 m mais tarde"],
  ];
  for (const [vmin, fundo, trava, dito] of casos) assert.equal(ganhar(vmin, fundo, trava), dito && `Quando a curva 4 te sai melhor, ${dito}.`);
  // É o que anda junto, não a causa, em nenhuma língua; e nada cai por ser comprido.
  for (const l of LINGUAS) {
    const [e, mas] = [ganhar(5, -9, 0, l), ganhar(-5, -9, 0, l)];
    for (const x of [e, mas]) {
      assert.match(x, /5 km\/h.* 9 m/);
      assert.doesNotMatch(x, /porque|por isso|por eso|because|\bso\b|thanks/i);
    }
    assert.match(mas, /, (mas|pero|but) /);
    assert.doesNotMatch(e, /, (mas|pero|but) /);
  }
});

/** Só a curva 4: [tempo da volta, perda medida pela app, velocidade mínima]. */
const naCurva4 = (vs: [tempo_ms: number | null, delta_ms: number | null, vmin_kmh: number][]) =>
  vs.map(([tempo_ms, delta_ms, vmin_kmh], i) => volta(i + 1, tempo_ms, { corner_metrics: [{ curva: 4, delta_ms, vmin_kmh, travagem_m: null, aceleracao_m: null }] }));
const semParagem = () => false;
/** A perda de cada volta contada do mesmo ponto; null se não se sabe. */
const naMesmaBase = (vs: VoltaDebrief[], parou: (n: number) => boolean = semParagem) => {
  const c = passagensComparaveis(vs, parou);
  return vs.map((v) => c.get(v.numero)?.find((m) => m.curva === 4)?.delta_ms ?? null);
};

test("um piloto que melhora: as passagens mais rápidas são mesmo as mais rápidas", () => {
  // Tempos na curva: 6600, 6450, 6300, 6150, 6000 e depois à volta de 6050. Cada uma face à melhor até ali.
  const curva = [6600, 6450, 6300, 6150, 6000, 6040, 6060, 6030, 6080, 6050, 6070, 6040];
  const vmin = [90, 95, 102, 110, 120, 118, 117, 118, 116, 117, 116, 118];
  const laps = naCurva4(curva.map((ms, i) => [84_000 + ms, i === 0 ? null : ms - Math.min(...curva.slice(0, i)), vmin[i]]));
  assert.deepEqual(laps.map((v) => v.corner_metrics![0].delta_ms), [null, -150, -150, -150, -150, 40, 60, 30, 80, 50, 70, 40]);
  assert.deepEqual(naMesmaBase(laps), curva.map((ms) => ms - 6600));
  assert.equal(de(valoresChamada(dados(com(laps, OFICIAL)), PT)).curva_4_ganhar, "Quando a curva 4 te sai melhor, levas mais 2 km/h no ponto mais lento.");
  // Só pela perda que a app mediu, dizia-se o contrário.
  assert.deepEqual(diferencasNaCurva(laps.flatMap((v) => v.corner_metrics!), true), [{ em: "vmin", x: -16 }]);
});

test("contra que volta foi medida cada passagem: se não se sabe, não entra", () => {
  assert.deepEqual(naMesmaBase(naCurva4([[90_000, null, 1], [89_000, -100, 1], [89_500, 30, 1], [88_000, -50, 1], [88_100, 20, 1]])), [0, -100, -70, -150, -130]);
  assert.deepEqual(naMesmaBase(naCurva4([[90_000, null, 1], [90_000, 10, 1], [91_000, 5, 1]])), [0, 10, 5], "empate: fica a primeira");
  // Medida antes de haver referência (foi depois, contra a volta 2): nem entra nem serve de referência.
  assert.deepEqual(naMesmaBase(naCurva4([[80_000, 500, 1], [90_000, null, 1], [91_000, 5, 1]])), [null, 0, 5]);
  // Uma volta que não contou, ou das boxes, nunca é referência, por mais rápida que seja.
  const invalida = naCurva4([[90_000, null, 1], [85_000, -900, 1], [89_900, -20, 1]]).map((v, i) => ({ ...v, valida: i !== 1 }));
  assert.deepEqual(naMesmaBase(invalida), [0, null, -20]);
  assert.deepEqual(naMesmaBase(naCurva4([[90_000, null, 1], [85_000, -900, 1], [89_900, -20, 1]]), (n) => n === 2), [0, null, -20]);
  // Sem tempo oficial só é referência enquanto não houver outra; entre duas assim, não se sabe qual ficou.
  assert.deepEqual(naMesmaBase(naCurva4([[null, null, 1], [90_000, 40, 1], [null, -30, 1], [90_500, 10, 1]])), [0, 40, 10, 50]);
  assert.deepEqual(naMesmaBase(naCurva4([[null, null, 1], [null, -30, 1], [90_000, 40, 1]])), [0, -30, null]);
  // A melhor não ficou com esta curva medida: as que se compararam com ela também não se sabem.
  const semCurva = naCurva4([[90_000, null, 1], [89_000, -100, 1], [89_500, 30, 1]]);
  semCurva[1].corner_metrics = [{ ...semCurva[1].corner_metrics![0], curva: 5 }];
  assert.deepEqual(naMesmaBase(semCurva), [0, null, null]);
  // Uma segunda volta sem com que se comparar: a pista mudou, e cada condição tem a sua referência.
  assert.deepEqual(naMesmaBase(naCurva4([[90_000, null, 1], [91_000, 40, 1], [99_000, null, 1], [98_000, -30, 1], [90_500, 10, 1]])), [0, 40, null, null, null]);
  // Até à app 0.2.1, a primeira referência vinha sem curvas nenhumas.
  const antiga = naCurva4([[95_000, null, 1], [90_000, null, 1], [89_000, -100, 1], [89_500, 30, 1]]).map((v, i) => (i < 2 ? { ...v, corner_metrics: [] } : v));
  assert.deepEqual(naMesmaBase(antiga), [null, null, -100, -70]);
  // Duas assim: se a primeira servisse de referência, a segunda já trazia a perda. A referência é a segunda.
  antiga[2] = { ...antiga[2], tempo_ms: 92_000 };
  assert.deepEqual(naMesmaBase(antiga), [null, null, -100, 30]);
});

test("simulação: sem ruído nas medidas, o conselho nunca sai ao contrário, melhore o piloto muito ou nada", () => {
  // Um piloto INVENTADO em que mais velocidade e acelerador mais cedo são sempre menos tempo na curva. Aprende
  // ao longo da sessão, e a app mede cada volta contra a mais rápida até ali. A sorte vem de um gerador com semente.
  let semente = 7;
  const sorte = () => (semente = (semente * 1_664_525 + 1_013_904_223) >>> 0) / 2 ** 32;
  const desvio = () => sorte() + sorte() + sorte() + sorte() - 2;
  const sessao = (n: number, melhora: number) => {
    let melhor: { tempo: number; curva: number } | null = null;
    return Array.from({ length: n }, (_, i) => {
      const falta = melhora * Math.exp(-i / 4);
      const curva = 6000 + falta + 100 * desvio();
      const tempo = Math.round(84_000 + 4 * falta + 300 * desvio() + curva);
      const valida = sorte() > 0.1;
      const v = volta(i + 1, tempo, {
        valida, corner_metrics: [{ curva: 4, delta_ms: melhor && Math.round(curva - melhor.curva), vmin_kmh: 120 - (curva - 6000) / 20, travagem_m: null, aceleracao_m: 700 + (curva - 6000) / 8 }],
      });
      if (valida && (!melhor || tempo < melhor.tempo)) melhor = { tempo, curva };
      return v;
    });
  };
  let [ditos, trocados, semBase] = [0, 0, 0];
  for (const [n, melhora] of [[12, 0], [20, 0], [12, 300], [20, 300], [20, 600], [30, 600]]) {
    for (let k = 0; k < 150; k++) {
      const laps = sessao(n, melhora);
      const dito = de(valoresChamada(dados(com(laps, OFICIAL)), PT)).curva_4_ganhar;
      if (!dito) continue;
      ditos++;
      if (/menos|mais tarde/.test(dito)) trocados++;
      const cruas = voltasLimpas([], laps, []).flatMap((v) => v.corner_metrics!);
      if (diferencasNaCurva(cruas, true).some((x) => (x.em === "vmin" ? x.x < 0 : x.x > 0))) semBase++;
    }
  }
  assert.ok(ditos > 100, `só ${ditos} conselhos`);
  assert.equal(trocados, 0);
  assert.ok(semBase > 10, `pela perda que a app mediu trocavam-se ${semBase} de ${ditos}: a simulação tem de o mostrar`);
});

test("uma volta, um contacto, uma volta medida: no singular", () => {
  const c = [{ curva: 4, travagem_m: null, vmin_kmh: null, aceleracao_m: null, delta_ms: 100 }];
  const resumo = { contactos: 1, penalizacoes: 1, saidas_pista: 1, voltas_apagadas: 1 };
  const consumo = [{ numero: 1, combustivel_kg: null, desgaste_pct: 3, composto: 17 }];
  const v = de(valoresChamada(dados(com([volta(1, 80_000, { corner_metrics: c })]), { ...VAZIAS, resumo, consumo }), PT));
  assert.equal(v.voltas, "Nesta sessão ficou gravada 1 volta.");
  assert.equal(v.voltas_validas, "Fizeste 1 volta que contou.");
  assert.equal(v.curva_4, "Na curva 4 perdeste 0,1 s, mas só com 1 volta medida.");
  assert.equal(v.contactos, "Tiveste 1 contacto.");
  assert.equal(v.penalizacoes, "Tiveste 1 penalização.");
  assert.equal(v.saidas_pista, "Saíste da pista 1 vez.");
  assert.equal(de(valoresChamada(dados(com([volta(1, 80_000, { valida: false })])), PT)).sem_valida, "Fizeste 1 volta completa, mas não contou.");
  assert.equal(textoFalado(v.voltas, "pt-PT"), "Nesta sessão ficou gravada uma volta.");
});

test("a curva onde mais variou e o ritmo no jogo de pneus: os números do cartão da equipa, e o que não se sabe", () => {
  const d = dados(...variada());
  const v = de(valoresChamada(d, PT));
  assert.equal(v.curva_varia, "Onde mais varias é na curva 3, o sítio onde travas ou levantas o pé muda uns 20 m de volta para volta.");
  assert.equal(v.ritmo_jogo_pneus, "Com os médios, da volta 2 à 8, os teus tempos subiram 0,06 s por volta.");
  assert.match(notasChamada(d, []), /burning fuel makes the car faster, so they may have lost more, and traffic is not known/);
  assert.deepEqual(montarConversa(d, PT)?.participantes, ["performance", "pneus"]);
  assert.match(de(valoresChamada(dados(...variada(true)), PT)).curva_varia, /^Onde mais varias é na curva 3, a velocidade no ponto mais lento muda uns 21 km\/h /);
  assert.doesNotMatch(notasChamada(dados(monza, leiturasMonza), []), /burning fuel/);
});

test("Monza: os valores são os medidos e as contas batem certo", () => {
  const d = dados(monza, leiturasMonza);
  const v = de(valoresChamada(d, PT));
  assert.equal(v.volta_13, "Na volta 13 fizeste 1:24,0, a tua melhor.");
  assert.equal(v.melhor_volta, "O teu melhor tempo foi 1:24,0, na volta 13.");
  assert.equal(v.melhor_volta_exata, "Ao milésimo, a tua melhor volta foi 1:24,000.");
  assert.equal(v.melhor_volta_nome, "tua volta de 1:24,0");
  assert.equal(v.onde_ganhar, "Onde costumas perder mais é na curva 1, 0,2 s por volta.");
  assert.equal(v.volta_tipica, "Numa volta típica fazes 1:26,5.");
  assert.equal(v.melhor_face_tipica, "A tua melhor volta foi 2,5 s mais rápida do que a tua volta típica.");
  assert.equal(v.volta_12_face_melhor, "A volta 12 foi 1,4 s mais lenta do que a tua melhor.");
  assert.equal(v.desgaste_medios, "Os médios gastam-se 3,3% por volta no pneu que mais sofre, mas só com 2 voltas medidas.");
  assert.equal(v.desgaste_macios_face_medios, "Os macios gastam-se mais depressa do que os médios, 5,5% por volta contra 3,3%, mas com poucas voltas medidas.");
  assert.equal(v.curva_8, "Na curva 8 costumas ganhar 0,4 s à tua melhor volta.");
  assert.equal(v.curva_melhor, "É na curva 8 que andas melhor, costumas ganhar lá 0,4 s à tua melhor volta.");
  assert.equal(v.curvas_piores_somadas, "Juntas, as curvas 1 e 7 costumam custar-te 0,2 s por volta.");
  assert.equal(v.paragem, "Paraste nas boxes entre as voltas 10 e 11 e trocaste os médios pelos macios.");
  assert.equal(v.setup_asa_frente_mudou, "Na volta 11 mudaste a asa da frente, de 4 para 5.");
  assert.equal(v.setup_asa_frente, "O último setup da sessão tinha a asa da frente em 5.");
  const c = montarConversa(d, PT)!;
  assert.deepEqual(c.participantes, ["performance", "diretor", "pneus"]);
  assert.equal(c.abertura, "Olá. Tenho aqui quem viu o ritmo, os limites de pista e os pneus. [[melhor_volta]]. [[onde_ganhar]]. Pegamos por aí?");
});

test("setores: o melhor de cada um, o típico e onde a melhor volta ainda ganha", () => {
  const s = com([
    volta(1, 90_000, { s1_ms: 30_000, s2_ms: 30_500, s3_ms: 29_500 }), volta(2, 90_300, { s1_ms: 29_800, s2_ms: 30_600, s3_ms: 29_900 }),
    volta(3, 90_600, { s1_ms: 30_300, s2_ms: 30_100, s3_ms: 30_200 }), volta(4, 88_000, { valida: false, s1_ms: 28_000, s2_ms: 30_000, s3_ms: 30_000 }),
  ]);
  const v = de(valoresChamada(dados(s), PT));
  assert.equal(v.setor_1_melhor, "No setor 1, o teu melhor foi 29,8 s, na volta 2.", "a volta que não contou não entra");
  assert.equal(v.setor_1_tipico, "No setor 1 costumas fazer 30,0 s.");
  assert.equal(v.setor_1_tipico_face_melhor, "No setor 1 costumas ficar a 0,2 s do teu melhor.");
  assert.equal(v.setor_2_na_melhor_volta, "Na tua melhor volta, o setor 2 ficou a 0,4 s do melhor que fizeste nesse setor.");
  assert.equal(v.setor_3_na_melhor_volta, "Na tua melhor volta fizeste também o teu melhor tempo no setor 3.");
  assert.equal(v.setor_a_ganhar, "Na tua melhor volta ainda tinhas 0,4 s a ganhar no setor 2, mais do que nos outros.");
  assert.equal(v.setores_somados, "Os teus melhores setores somados dão 1:29,4.");
  assert.equal(v.setores_somados_face_melhor, "Com os teus melhores setores na mesma volta, tiravas 0,6 s à tua melhor.");
  assert.equal(v.volta_4, "Na volta 4 fizeste 1:28,0, mas não contou.");
  // Como nas curvas, menos de 20 ms não é nada que se diga.
  const falta = (ms: number) => de(valoresChamada(dados(com([volta(1, 90_000, { s1_ms: 30_000 + ms, s2_ms: 30_000, s3_ms: 30_000 }), volta(2, 90_300, { s1_ms: 30_000, s2_ms: 30_100, s3_ms: 30_200 })])), PT));
  assert.deepEqual([falta(19).setor_a_ganhar, falta(19).setor_1_na_melhor_volta], [undefined, undefined]);
  assert.equal(falta(20).setor_a_ganhar, "Na tua melhor volta ainda tinhas 0,02 s a ganhar no setor 1, mais do que nos outros.");
  assert.equal(falta(20).setor_1_na_melhor_volta, "Na tua melhor volta, o setor 1 ficou a 0,02 s do melhor que fizeste nesse setor.");
});

test("volta ideal: a da grelha da página, e então a soma dos setores não aparece", () => {
  const s = com([
    volta(1, 60_000, { microsetores_ms: [20_000, 20_000, 20_000], s1_ms: 20_000, s2_ms: 20_000, s3_ms: 20_000 }),
    volta(2, 60_200, { microsetores_ms: [19_700, 20_500, 20_000], s1_ms: 19_700, s2_ms: 20_500, s3_ms: 20_000 }),
  ]);
  const v = de(valoresChamada(dados(s), PT));
  assert.equal(v.volta_ideal, "Se juntasses o teu melhor em cada bocado da pista, fazias 0:59,7.");
  assert.equal(v.ideal_face_melhor, "A tua volta ideal seria 0,3 s mais rápida do que a melhor que fizeste.");
  assert.equal(v.setores_somados, undefined);
});

test("poucas voltas: di-lo, e não há 'volta típica' com uma ou duas", () => {
  const c = (delta_ms: number) => [{ curva: 4, travagem_m: 1, vmin_kmh: 100, aceleracao_m: 2, delta_ms }];
  const v = de(valoresChamada(dados(com([volta(1, 80_000, { corner_metrics: c(50) }), volta(2, 80_100, { corner_metrics: c(150) })])), PT));
  assert.equal(v.curva_4, "Na curva 4 costumas perder 0,1 s por volta, mas só com 2 voltas medidas.");
  for (const r of ["volta_tipica", "melhor_face_tipica", "onde_ganhar", "curva_4_minima_face_tipica", "setor_1_tipico", "segunda_metade_face_primeira"]) assert.equal(v[r], undefined, r);
  assert.equal(de(valoresChamada(dados(com([volta(1, 80_000, { corner_metrics: c(50) })])), PT)).curva_4, "Na curva 4 perdeste 0,05 s, mas só com 1 volta medida.");
});

test("ritmo por pneu: só com voltas que cheguem de cada um", () => {
  const laps = [80_000, 80_200, 80_400, 81_000, 81_100, 81_500].map((ms, i) => volta(i + 1, ms));
  const consumo = laps.map((v, i) => ({ numero: v.numero, combustivel_kg: null, desgaste_pct: null, composto: i < 3 ? 16 : 18 }));
  const v = de(valoresChamada(dados(com(laps), { ...VAZIAS, consumo }), PT));
  assert.equal(v.ritmo_macios, "Com os macios costumas fazer 1:20,2.");
  assert.equal(v.ritmo_macios_face_duros, "Nesta sessão, com os macios andaste 0,9 s por volta mais depressa do que com os duros.");
  assert.equal(v.segunda_metade_face_primeira, undefined, "são pneus diferentes, não o ritmo do piloto");
  // Só se comparam nesta sessão: as notas avisam que não dizem qual é o melhor pneu.
  const notas = (vs: string[]) => notasChamada(dados(com(laps)), vs.map((ref) => ({ ref, texto: "", especialista: null })));
  assert.match(notas(["ritmo_macios_face_duros"]), /Pace on two kinds of tyres: [^\n]*does not say which is better/);
  assert.doesNotMatch(notas(["ritmo_macios", "desgaste_macios_face_duros"]), /two kinds of tyres/);
  const poucas = de(valoresChamada(dados(com(laps.slice(0, 5)), { ...VAZIAS, consumo: consumo.slice(0, 5) }), PT));
  assert.equal(poucas.ritmo_macios, undefined);
});

test("o ritmo na segunda metade: só as voltas limpas, e nunca com uma paragem pelo meio", () => {
  // A volta 1 é a do arranque e a 5 vem com trânsito: nenhuma mostra o ritmo do piloto.
  const tempos = [95_000, 80_600, 80_500, 80_700, 99_000, 80_100, 80_000, 80_200];
  const v = (ts: number[], consumo: LeiturasEquipa["consumo"]) => de(valoresChamada(dados(com(ts.map((ms, i) => volta(i + 1, ms))), { ...VAZIAS, consumo }), PT)).segunda_metade_face_primeira;
  const consumo = (composto: (n: number) => number, medida = (n: number) => n > 0) =>
    tempos.map((_, i) => ({ numero: i + 1, combustivel_kg: null, desgaste_pct: medida(i + 1) ? 3 : null, composto: medida(i + 1) ? composto(i + 1) : null }));
  const DITO = "Na segunda metade da sessão, a tua volta típica foi 0,5 s mais rápida do que na primeira.";
  assert.equal(v(tempos, consumo(() => 17)), DITO);
  assert.equal(v(tempos.slice(0, -1), consumo(() => 17)), undefined, "só ficavam cinco limpas");
  assert.equal(v(tempos, consumo((n) => (n < 5 ? 17 : 16))), undefined);
  // A app não mede o consumo na volta das boxes: a volta 5, muito mais lenta e sem ele, pode ter sido uma.
  assert.equal(v(tempos, consumo(() => 17, (n) => n !== 5)), undefined, "podem ser pneus novos do mesmo composto");
  assert.equal(v([95_000, 99_000, ...tempos.slice(1, 4), ...tempos.slice(5)], consumo(() => 17, (n) => n !== 2)), DITO, "antes da primeira volta limpa não muda nada");
  assert.equal(v(tempos, consumo(() => 17, (n) => n !== 3)), DITO, "sem consumo, mas a ritmo normal");
  assert.equal(v(tempos, []), undefined, "um jogo que não manda o consumo não mostra se houve paragem");
  assert.equal(v(tempos, undefined), undefined, "sem ler os pneus também não se sabe");
  assert.equal(de(valoresChamada(dados(monza, leiturasMonza), PT)).segunda_metade_face_primeira, undefined, "houve paragem");
});

test("nas voltas da paragem não se diz o que se perdeu como se fosse ritmo", () => {
  const v = de(valoresChamada(dados(monza, leiturasMonza), PT));
  for (const n of [10, 11]) {
    assert.ok(v[`volta_${n}`]);
    for (const r of ["face_melhor", "perdeu", "ganhou"]) assert.equal(v[`volta_${n}_${r}`], undefined, `volta_${n}_${r}`);
  }
  assert.ok(v.volta_9_face_melhor && v.volta_9_perdeu);
});

test("uma paragem que não se vê também não se diz como ritmo: o mesmo composto, ou um jogo que não manda os pneus", () => {
  // Corrida INVENTADA: entra nas boxes na volta 6 e sai na 7.
  const laps = [88_000, 83_400, 83_500, 83_600, 83_800, 89_900, 101_200, 82_600, 82_500, 82_700, 82_600, 82_800].map((ms, i) =>
    volta(i + 1, ms, { corner_metrics: [{ curva: 1, delta_ms: i === 0 ? null : ms - 83_000, vmin_kmh: null, travagem_m: null, aceleracao_m: null }] }));
  const consumo = laps.map((v) => ({ numero: v.numero, combustivel_kg: 1.5, desgaste_pct: 2.1, composto: 17 }));
  const semBoxes = consumo.filter((c) => c.numero !== 6 && c.numero !== 7);
  const v = (jogo: string, lido: typeof consumo) => de(valoresChamada(dados(com(laps, { jogo }), { ...VAZIAS, consumo: lido }), PT));
  for (const x of [v("f1-25", semBoxes), v("acc", [])]) {
    assert.equal(x.paragem, undefined);
    assert.equal(x.segunda_metade_face_primeira, undefined);
    for (const n of [6, 7]) {
      assert.ok(x[`volta_${n}`]);
      for (const r of ["face_melhor", "perdeu"]) assert.equal(x[`volta_${n}_${r}`], undefined, `volta_${n}_${r}`);
    }
    assert.equal(x.volta_5_face_melhor, "A volta 5 foi 1,3 s mais lenta do que a tua melhor.");
  }
  // Com o consumo medido não houve boxes: onde perdeu tempo é útil.
  assert.equal(v("f1-25", consumo).volta_7_perdeu, "Na volta 7, onde perdeste mais foi na curva 1, 18,2 s.");
});

test("um pneu só se gasta mais do que outro a partir de 0,2 pontos por volta", () => {
  const v = (a: number, b: number) => de(valoresChamada(dados(com([volta(1, 80_000)]), {
    ...VAZIAS, consumo: [a, b].map((desgaste_pct, i) => ({ numero: i + 1, combustivel_kg: null, desgaste_pct, composto: 16 + i })),
  }), PT)).desgaste_macios_face_medios;
  assert.deepEqual([v(2.45, 2.44), v(2.44, 2.25)], [undefined, undefined]);
  assert.match(v(4.6, 4.4), /4,6% por volta contra 4,4%/);
});

test("o sítio onde trava nunca se diz, nem os que estão certos nem os suspeitos", () => {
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
  assert.equal(v.volta_2_anulada, "A volta 2 foi anulada perto da curva 2.");
  assert.equal(v.volta_3_anulada, "A volta 3 foi anulada aos 3,1 km.");
  assert.equal(v.volta_4_anulada, "A volta 4 já começou anulada.");
  assert.equal(v.volta_4, undefined, "sem tempo não há valor");
  assert.equal(v.volta_2_perdeu, "Na volta 2, onde perdeste mais foi na curva 2, 0,2 s.");
  assert.equal(v.volta_2_ganhou, undefined);
  assert.equal(v.volta_1_ganhou, "Na volta 1, onde ganhaste mais foi na curva 1, 0,3 s.");
});

test("mais de 200 voltas: o total, a melhor e a típica contam com todas, como na página", () => {
  const laps = Array.from({ length: 240 }, (_, i) => volta(i + 1, i === 229 ? 100_000 : i < 100 ? 105_000 : 103_000));
  const d = dados(com(laps, { jogo: "iracing" }));
  const v = de(valoresChamada(d, PT));
  assert.equal(v.voltas, "Nesta sessão ficaram gravadas 240 voltas.");
  assert.equal(v.melhor_volta, "O teu melhor tempo foi 1:40,0, na volta 230.");
  assert.equal(v.volta_tipica, "Numa volta típica fazes 1:43,0.");
  assert.match(montarConversa(d, PT)!.abertura, /\[\[melhor_volta\]\]/);
});

test("uma corrida longa: até 250 valores e 64 KB, e o mais importante nunca fica de fora", () => {
  const d = dados(LONGA, leiturasMonza, { mensagens: Array.from({ length: 100 }, (_, i) => ({ papel: "piloto" as const, texto: `fala ${i} ${"ção ".repeat(240)}` })) });
  const c = montarConversa(d, PT)!;
  assert.equal(valoresChamada(d, PT).length, MAX_VALORES);
  assert.ok(new TextEncoder().encode(JSON.stringify(c)).length < LIMITES.corpoChamada);
  const v = de(c.valores);
  for (const r of ["volta_1", "melhor_volta", "volta_tipica", "onde_ganhar", "melhor_volta_nome", "curva_27_nome", "desgaste_medios", "setor_1_melhor", "curva_27"]) assert.ok(v[r], r);
  assert.ok(c.notas.length <= LIMITES.notas);
  assert.match(c.notas, /fala 99 /, "a última fala está lá");
  assert.doesNotMatch(c.notas, /fala 0 /);
  // Se nem o corpo couber, saem os menos importantes.
  const comprida = dados(LONGA, leiturasMonza);
  assert.ok(valoresChamada(comprida, { ...PT, valores: { ...PT.valores, volta_dif: `${"€".repeat(100)} {volta} {s}` } }).length <= MAX_VALORES);
});

test("a corrida longa com os dados do carro continua a caber, e o que é da corrida e do carro está lá", () => {
  const c = montarConversa(dados(LONGA, CARRO_LONGA, {}, "pt-PT", retas(0)), PT)!;
  const corpo = new TextEncoder().encode(JSON.stringify(c)).length;
  assert.ok(c.valores.length <= MAX_VALORES && corpo < LIMITES.corpoChamada && c.notas.length <= LIMITES.notas, `${c.valores.length} valores, ${corpo} bytes`);
  const v = de(c.valores);
  for (const r of ["corrida_incidentes", "setup_corrida", "bateria_vazia", "reta_gasta", "reta_vazia", "pneu_quente", "melhor_volta", "curva_27_nome"]) assert.ok(v[r], r);
  // Tudo o que as notas mandam dizer existe.
  for (const linha of c.notas.split("\n").filter((x) => /^(Summary|Went well|\d\.)/.test(x))) {
    for (const r of linha.split(" The time")[0].split(" How much")[0].match(/\b[a-z]+(?:_[a-z\d]+)+\b/g) ?? []) assert.ok(v[r], `${r}: ${linha}`);
  }
});

test("a corrida e o carro: as frases, quem as diz, e o que as notas mandam fazer com elas", () => {
  const d = dados(corridaExemplo, leiturasExemplo, {}, "pt-PT", retas(0));
  const vs = valoresChamada(d, PT);
  const v = de(vs);
  assert.deepEqual(vs.slice(0, 6).map((x) => x.ref), ["onde_ganhar", "curva_2_ganhar", "corrida_resumo", "corrida_incidentes", "corrida_partes", "setup_corrida"]);
  assert.equal(v.corrida_resumo, "Fizeste 14 voltas com uma paragem, no fim da volta 6.");
  assert.equal(v.corrida_incidentes, "Tiveste 4 contactos e nenhuma penalização.");
  assert.equal(v.corrida_partes, "Depois da paragem a tua volta típica foi 0,4 s mais rápida do que antes, já com pneus mais frescos e menos combustível.");
  assert.equal(v.setup_corrida, "Correste com a asa da frente em 31, a de trás em 22, a repartição da travagem em 54 e o diferencial a acelerar em 45.");
  const mexeu = [...leiturasExemplo.setups!.slice(1), { numero: 1, setup: { ...(leiturasExemplo.setups![0].setup as object), diferencial_acelerar: 50 } }];
  assert.match(de(valoresChamada(dados(corridaExemplo, { ...leiturasExemplo, setups: mexeu }), PT)).setup_corrida, /^No fim tinhas a asa da frente em 31, .* em 45\.$/);
  assert.equal(v.combustivel_partida, "Para uma corrida igual chegavam 19 kg à partida em vez de 24, com uma volta de margem.");
  assert.equal(v.reta_vazia, "Chegaste quase sem bateria à travagem da curva 3, em 5 das 7 voltas que vimos.");
  const quem = Object.fromEntries(vs.map((x) => [x.ref, x.especialista]));
  assert.deepEqual([quem.corrida_resumo, quem.bateria_vazia, quem.pneus_fim, quem.travao_quente], [null, "energia", "pneus", "sistemas"]);
  const c = montarConversa(d, PT)!;
  assert.ok(c.participantes.includes("energia"));
  assert.match(c.notas, /\nSummary: corrida_incidentes\.\nWent well: corrida_partes, setor_1_na_melhor_volta\.\nOnly if they ask: corrida_resumo, setup_corrida\.\nPriorities:\n1\. Fuel at the start: combustivel_partida, then combustivel_sobra\. [^\n]* start with combustivel_partida_nome, and put it in the decision too\./);
  assert.match(c.notas, /\n2\. Battery: reta_vazia, then reta_gasta\. [^\n]*\n3\. Driving: onde_ganhar, then curva_2_ganhar\. /);
  assert.equal(v.combustivel_partida_nome, "19 kg de combustível");
  assert.match(c.notas, /\nSetup in this game \(/);
  assert.match(c.notas, /never of a capacity/);
  // Abre pela primeira prioridade, a mesma das notas: a curva daqui vale pouco. Sem ela, pelo que houver.
  assert.match(c.abertura, /\[\[melhor_volta\]\]\. \[\[combustivel_partida\]\]\. Pegamos por aí\?$/);
  assert.match(c.abertura, /o combustível[^.]*a bateria/, "quem viu o combustível viu a bateria: apresentam-se os dois");
  assert.match(aberturaChamada(vs.filter((x) => x.ref !== "onde_ganhar"), [], PT), /\[\[melhor_volta\]\]\. \[\[combustivel_partida\]\]/);
});

test("os incidentes: primeiro o que houve, e nunca 'tiveste nenhum'", () => {
  const dito = (contactos: number, penalizacoes: number, l = LINGUAS[0]) =>
    de(valoresChamada(dados(corridaExemplo, { ...leiturasExemplo, resumo: { ...leiturasExemplo.resumo!, contactos, penalizacoes } }, {}, l[1]), textos(l))).corrida_incidentes;
  assert.equal(dito(0, 1), "Tiveste 1 penalização e nenhum contacto.");
  assert.equal(dito(0, 0), "Não tiveste contactos nem penalizações.");
  assert.equal(dito(2, 1), "Tiveste 2 contactos e 1 penalização.");
  // Em inglês "You had no contacts" está certo; nas outras três, não.
  for (const l of LINGUAS.slice(0, 3)) for (const [c, p] of [[0, 3], [0, 0], [1, 0]]) assert.doesNotMatch(dito(c, p, l), /^(Tiveste|Você teve|Tuviste) (nenhum|ning[úu]n)/i, l[1]);
});

test("numa corrida que não se viu acabar, as notas dizem-no e o número de voltas não entra", () => {
  const c = (terminou: boolean | null) => montarConversa(dados(corridaExemplo, { ...leiturasExemplo, resumo: { ...leiturasExemplo.resumo!, terminou } }), PT)!;
  assert.match(c(false).notas, /\nThe race was not finished, or the app did not see it finish: [^\n]+\nSummary: voltas, corrida_incidentes\./);
  assert.match(c(null).notas, /\nWhether the race was finished was not recorded: never say it was\.\n/);
  for (const t of [false, null]) {
    const v = de(c(t).valores);
    assert.deepEqual([v.corrida_resumo, v.combustivel_partida, v.combustivel_partida_nome], [undefined, undefined, undefined]);
    assert.equal(v.voltas, "Nesta sessão ficaram gravadas 14 voltas.");
  }
});

test("uma curva que a melhor volta não mediu: a comparação é com a melhor até ali, e a frase di-lo", () => {
  // Na volta 8, a melhor, a curva 4 ficou por medir.
  const s = { ...corridaExemplo, laps: corridaExemplo.laps.map((v) => (v.numero === 8 ? { ...v, corner_metrics: v.corner_metrics!.filter((c) => c.curva !== 4) } : v)) };
  const v = de(valoresChamada(dados(s, leiturasExemplo), PT));
  assert.equal(v.curva_4, "Na curva 4 costumas ganhar 0,04 s à melhor volta que já tinhas feito.");
  assert.equal(v.curva_melhor, undefined, "não passa por ser a melhor: a volta com que se compara era mais lenta");
  // Sem nenhuma curva medida na melhor volta, é a que há, com a frase que o diz.
  const nua = { ...corridaExemplo, laps: corridaExemplo.laps.map((v) => (v.numero === 8 ? { ...v, corner_metrics: null } : v)) };
  assert.equal(de(valoresChamada(dados(nua, leiturasExemplo), PT)).curva_melhor, "É na curva 4 que andas melhor, costumas ganhar lá 0,04 s à melhor volta que já tinhas feito.");
  assert.equal(v.curva_1, "Na curva 1 costumas fazer quase o mesmo tempo que na tua melhor volta.");
});

test("uma curva medida em três de treze voltas não abre a conversa nem é a melhor dele, mas continua na lista", () => {
  // A 3 faz-se a fundo: só se mede quando ele levanta o pé. A 2 custa-lhe em todas.
  const com3 = (ms: number) => com(Array.from({ length: 14 }, (_, i) => volta(i + 1, 90_000 + (i && 130 + i), {
    corner_metrics: [2, 3].filter((curva) => curva === 2 || [0, 3, 8, 11].includes(i))
      .map((curva) => ({ curva, delta_ms: i === 0 ? null : curva === 2 ? 130 + i : ms, travagem_m: null, vmin_kmh: null, aceleracao_m: null })),
  })));
  const perde = dados(com3(350));
  const v = de(valoresChamada(perde, PT));
  assert.equal(v.onde_ganhar, "Onde costumas perder mais é na curva 2, 0,1 s por volta.");
  assert.match(v.curva_3, /0,4 s/);
  assert.equal(v.curvas_piores_somadas, undefined);
  const ganha = dados(com3(-350));
  assert.equal(de(valoresChamada(ganha, PT)).curva_melhor, undefined);
  assert.deepEqual(ganha.contexto.plano!.correuBem, []);
});

test("notas cheias: as últimas falas têm lugar, e o que sai primeiro são as decisões antigas", () => {
  const anteriores = Array.from({ length: 10 }, (_, i) => ({ tipo: "nota", texto: `decisão ${i} ${"y".repeat(300)}`, created_at: "2026-01-01T00:00:00Z", condicoes: null }));
  const programas = Array.from({ length: 28 }, (_, i) => `- programa ${i} ${"z".repeat(85)}`).join("\n");
  const mensagens = Array.from({ length: 30 }, (_, i) => ({ papel: (i % 2 ? "engenheiro" : "piloto") as "engenheiro" | "piloto", texto: `fala ${i} ${"w".repeat(240)}` }));
  const com = (m: typeof mensagens) => notasChamada(dados(corridaExemplo, leiturasExemplo, { mensagens: m, contexto: { anteriores, programas } as unknown as DadosConversa["contexto"] }), valoresChamada(dados(corridaExemplo, leiturasExemplo), PT));
  const n = com(mensagens);
  assert.ok(n.length <= LIMITES.notas, String(n.length));
  const falas = n.split("The debrief so far")[1].match(/fala \d+/g)!;
  assert.ok(falas.length >= 10 && falas.at(-1) === "fala 29", falas.join());
  assert.match(n, /decisão 0 [^]*decisão 2 /, "ficam as mais recentes");
  assert.doesNotMatch(n, /decisão 9 /);
  // Sem conversa ainda, o lugar é todo do que se combinou e dos programas.
  assert.ok(com([]).split("decisão").length > n.split("decisão").length);
});

test("sem os dados do carro: nada deles nos valores nem nas notas, e o resto da conversa igual", () => {
  const refs = (l: LeiturasEquipa, r?: Facto[]) => valoresChamada(dados(corridaExemplo, l, {}, "pt-PT", r), PT);
  const sem = { ...leiturasExemplo, linhasCarro: undefined };
  const DO_CARRO = /^(combustivel_(sobra|partida)|bateria_|reta_|pneus_|pneu_quente|travao_quente)/;
  // Mesmo que alguém passasse factos das retas, sem as linhas não entram.
  assert.deepEqual(refs(sem, retas(0)), refs(leiturasExemplo, retas(0)).filter((v) => !DO_CARRO.test(v.ref)));
  const n = montarConversa(dados(corridaExemplo, sem), PT)!.notas;
  assert.doesNotMatch(n, /bateria_|combustivel_partida|never of a capacity/);
  assert.doesNotMatch(montarConversa(dados(corridaExemplo, sem), PT)!.abertura, /bateria/);
  assert.match(n, /tyre temperatures[^\n]* on the Car tab/);
  assert.match(n, /\nPriorities:\n1\. Driving: /);
  // Nos outros jogos não se diz onde se muda o setup.
  assert.doesNotMatch(montarConversa(dados({ ...corridaExemplo, jogo: "acc" }, { ...sem, extras: false }), PT)!.notas, /Setup in this game/);
});

test("a posição, os outros pilotos e a volta de cada contacto: diz-se que não se tem, em todas as sessões", () => {
  for (const d of [dados(corridaExemplo, leiturasExemplo), dados(monza, leiturasMonza), dados(com([volta(1, 80_000)]))]) {
    assert.match(notasChamada(d, []), /Never in the sheet: the driver's position, other drivers' data, and on which lap each contact or penalty happened\. Say you do not have it/);
  }
  // Com os do carro, as temperaturas já não estão todas de fora.
  assert.doesNotMatch(notasChamada(dados(corridaExemplo, leiturasExemplo), []), /tyre temperatures/);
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
    decisoes: [{ tipo: "setup", texto: "Asa da frente a 25 (dito por ti)." }, { tipo: "nota", texto: "ver [[volta_1]] <Pneus>já</Pneus>" }, { tipo: "nota", texto: "x".repeat(200) }],
    contexto: { anteriores: [anterior("Travar antes na curva 2 (Na curva 2 costumas perder 0,2 s por volta)"), anterior("curva 9 em terceira", { curvas: "oficiais" })] } as DadosConversa["contexto"],
  });
  const valores = valoresChamada(d, PT);
  assert.deepEqual(valores.filter((v) => v.ref.startsWith("combinado")).map((v) => v.texto).slice(0, 2), [
    "Neste debrief já combinámos isto, asa da frente a 25, dito por ti.", "Num debrief anterior combinámos isto, travar antes na curva 2.",
  ]);
  const notas = notasChamada(d, valores);
  assert.doesNotMatch(notas, /[[\]<>]/);
  assert.match(notas, /Already agreed in this debrief \(do not register again\):\n- Asa da frente a 25 \(dito por ti\)\.\n- ver volta_1/);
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
  assert.match(n, /always against the driver's own laps, never other drivers\. [^\n]*curvas_piores_somadas\) is their clean laps against their best lap of the session; in one lap [^\n]*best lap up to then/);
  assert.match(n, /curva_…_ganhar: [^\n]*not proven to be the cause/);
  assert.match(n, /rounded for the ear[^\n]*melhor_volta_exata, only if the driver asks/);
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
  assert.doesNotMatch(notasChamada(sem, []), /debrief so far|_ganhar|_exata/);
  // Um "f1" de antes de a app guardar a categoria pode ter sido de F2: não se dá um carro como certo.
  assert.match(notasChamada(dados(com([volta(1, 80_000)], { jogo: "f1-25", carro: "f1" })), []), /category not recorded/);
});

test("a abertura de quem já falou desta sessão não repete o começo", () => {
  const d = dados(monza, leiturasMonza);
  const vs = valoresChamada(d, PT);
  const sem = vs.filter((v) => v.ref !== "onde_ganhar");
  assert.equal(aberturaChamada(vs, ["pneus"], PT, undefined, true), "Olá outra vez. [[onde_ganhar]]. Pegamos por aí?");
  assert.equal(aberturaChamada(sem, ["pneus"], PT, undefined, true), "Olá outra vez. Por onde queres pegar?");
  assert.equal(aberturaChamada(vs, ["pneus"], PT, "desgaste_medios", true), "Olá outra vez. [[desgaste_medios]]. Pegamos por aí?", "pega na primeira prioridade");
  assert.equal(aberturaChamada(sem, [], PT), "Olá. [[melhor_volta]]. [[penalizacoes]]. Como é que te correu?");
  assert.equal(aberturaChamada(vs, ["pneus"], PT), "Olá. Tenho aqui quem viu os pneus. [[melhor_volta]]. [[onde_ganhar]]. Pegamos por aí?");
});

test("os textos ao piloto dizem 'conversa', nunca 'chamada'", () => {
  for (const l of LINGUAS) assert.doesNotMatch(JSON.stringify(dicionario(l[0]).conta.sessoes.conversaDados), /chamada|llamada|\bcall|\bligar|desligar/i, l[1]);
});

test("em português de Portugal não há gerúndios", () => {
  assert.doesNotMatch(JSON.stringify([PT.valores, PT.setup, PT.abertura, PT.areas]), /\b(?!quando\b)\p{L}+[aei]ndo\b/iu);
});

test("os nomes entram a meio de uma frase com o artigo ou a preposição que a IA lhes puser", () => {
  for (const [l, fonte, dito] of [
    [LINGUAS[0], "Na [[melhor_volta_nome]] foste a fundo mais cedo.", "Na tua volta de 1:24,0 foste a fundo mais cedo."],
    [LINGUAS[1], "Na [[melhor_volta_nome]] você acelerou antes.", "Na sua volta de 1:24,0 você acelerou antes."],
    [LINGUAS[2], "En [[melhor_volta_nome]] fuiste a fondo antes.", "En tu vuelta de 1:24,0 fuiste a fondo antes."],
    [LINGUAS[3], "On [[melhor_volta_nome]] you were earlier on the throttle.", "On your lap of 1:24.0 you were earlier on the throttle."],
  ] as const) {
    const valores = valoresChamada(dados(monza, leiturasMonza, {}, l[1]), textos(l as (typeof LINGUAS)[number]));
    assert.deepEqual(verificarFrase({ fonte, etiqueta: null }, { valores, participantes: [], lingua: l[1] }).map((f) => f.texto), [dito]);
  }
});
