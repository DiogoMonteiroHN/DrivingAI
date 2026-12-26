// node --experimental-strip-types --test supabase/functions/voz/falado.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { textoFalado } from "./falado.ts";

/** Cada linha: o que está escrito e o que se diz. */
function casos(lingua: string, linhas: [string, string][]) {
  for (const [escrito, dito] of linhas) {
    assert.equal(textoFalado(escrito, lingua), dito, `${lingua}: ${escrito}`);
    // Com espaços não separáveis (os que o site usa entre o número e a unidade) é igual.
    assert.equal(textoFalado(escrito.replace(/(\d) (?=\p{L}|[%°])/gu, "$1\u00a0"), lingua).replace(/\s/g, " "), dito, `nbsp: ${escrito}`);
  }
}

test("a frase da queixa: +0,370 s e 126 km/h por palavras", () => {
  casos("pt-PT", [[
    "Na curva 6 perdes +0,370 s, com mínima de 126 km/h.",
    "Na curva seis perdes mais trezentas e setenta milésimas, com mínima de cento e vinte e seis quilómetros por hora.",
  ]]);
});

test("tempos de volta: o valor escrito, com vírgula ou ponto", () => {
  casos("pt-PT", [
    ["1:35,306", "um minuto e trinta e cinco vírgula trezentos e seis"],
    ["1:35.306", "um minuto e trinta e cinco vírgula trezentos e seis"],
    ["2:03,045", "dois minutos e três vírgula zero quarenta e cinco"],
    ["1:30,005", "um minuto e trinta vírgula zero zero cinco"],
    ["1:00,250", "um minuto e zero vírgula duzentos e cinquenta"],
    ["1:35,000", "um minuto e trinta e cinco segundos"],
    ["1:59,960", "um minuto e cinquenta e nove vírgula novecentos e sessenta"],
    ["0:58,204", "cinquenta e oito vírgula duzentos e quatro segundos"],
    ["58,204", "cinquenta e oito vírgula duzentos e quatro"],
    ["1 minuto e 35,306 segundos", "um minuto e trinta e cinco vírgula trezentos e seis segundos"],
    ["1m35,306s", "um minuto e trinta e cinco vírgula trezentos e seis"],
    ["1:02:03,456", "uma hora, dois minutos e três vírgula quatrocentos e cinquenta e seis"],
    ["+1:05,3", "mais um minuto e cinco vírgula três"],
    // Sem decimais pode ser um tempo ou uma hora do dia: não se escolhe.
    ["baixar do 1:45", "baixar do um quarenta e cinco"],
    ["1:05", "um zero cinco"],
    // Dois tempos parecidos continuam diferentes.
    ["de 1:44,420 para 1:44,373", "de um minuto e quarenta e quatro vírgula quatrocentos e vinte para um minuto e quarenta e quatro vírgula trezentos e setenta e três"],
    // Dois pontos a seguir ao tempo não lhe tiram as décimas.
    ["a ideal é 1:43,958: há 0,415 s", "a ideal é um minuto e quarenta e três vírgula novecentos e cinquenta e oito: há quatrocentas e quinze milésimas"],
  ]);
  casos("pt-BR", [["1:14,016", "um minuto e quatorze vírgula zero dezesseis"]]);
  casos("es-ES", [
    ["1:35,306", "un minuto y treinta y cinco coma trescientos seis"],
    ["2:01,045", "dos minutos y uno coma cero cuarenta y cinco"],
    ["1 minuto y 35,306 segundos", "un minuto y treinta y cinco coma trescientos seis segundos"],
  ]);
  casos("en-GB", [
    ["1:35.306", "one minute thirty-five point three zero six"],
    ["2:03.045", "two minutes three point zero four five"],
    ["1 minute 23.456", "one minute twenty-three point four five six"],
    ["58.031 seconds", "fifty-eight point zero three one seconds"],
    // "The 1:44s" é a casa dos 1:44, não são segundos; com decimais ou espaço, são.
    ["You're in the 1:44s, so the low 1:43s are on.", "You're in the one forty-fours, so the low one forty-threes are on."],
    ["1:46s or 1:50s", "one forty-sixes or one fifties"],
    ["get into the 58s", "get into the fifty-eights"],
    ["the 10s penalty, a 58s lap", "the ten seconds penalty, a fifty-eight seconds lap"],
    ["1:43.5s", "one minute forty-three point five seconds"],
    ["1:44 s", "one forty-four seconds"],
  ]);
});

test("diferenças: sinal, singular e plural, nunca zero quando há diferença", () => {
  casos("pt-PT", [
    ["+0,370 s", "mais trezentas e setenta milésimas"],
    ["+ 0,370 s", "mais trezentas e setenta milésimas"],
    ["-0,271 s", "menos duzentas e setenta e uma milésimas"],
    ["−0,271 s", "menos duzentas e setenta e uma milésimas"],
    ["–0,271 s", "menos duzentas e setenta e uma milésimas"],
    ["T6: - 0,271 s", "T seis: menos duzentas e setenta e uma milésimas"],
    ["0.042 s", "quarenta e duas milésimas"],
    ["0,001 s", "uma milésima"],
    ["0,1 s", "uma décima"],
    ["0,2 s", "duas décimas"],
    ["0,500 s", "cinco décimas"],
    ["0,5 segundos", "cinco décimas"],
    ["0,37s", "trinta e sete centésimas"],
    ["370 ms", "trezentas e setenta milésimas"],
    ["1225 ms", "um vírgula duzentos e vinte e cinco segundos"],
    ["+1,225 s", "mais um vírgula duzentos e vinte e cinco segundos"],
    ["+1.225 s", "mais um vírgula duzentos e vinte e cinco segundos"],
    ["1,0 s", "um segundo"],
    ["+0,000 s", "zero segundos"],
    ["+0,370", "mais zero vírgula trezentos e setenta"],
    ["entre 0,2 e 0,3 s", "entre duas décimas e três décimas"],
    ["0,3-0,4 s", "três décimas a quatro décimas"],
    ["0,2s-0,3s", "duas décimas a três décimas"],
    ["Baixaste a perda de 0,370 para 0,120 s.", "Baixaste a perda de trezentas e setenta milésimas para cento e vinte milésimas."],
    ["os 0,3 segundos que perdes", "as três décimas que perdes"],
    ["aos 0,3-0,4 s", "às três décimas a quatro décimas"],
    ["uns 0,1 segundos", "uns zero vírgula um segundos"],
    ["uns 1 ms", "uns zero vírgula zero zero um segundos"],
    ["nos primeiros 0,2-0,3 s", "nos primeiros zero vírgula dois a zero vírgula três segundos"],
    ["menos 0,3 s", "menos três décimas"],
    // O travessão não é um sinal.
    ["curva 3 - 0,2 s", "curva três - duas décimas"],
    // Nem numa lista (o site junta as linhas): só depois de uma curva ou de um setor.
    ["- 0,3 s na curva 6. - 0,2 s na curva 8.", "- três décimas na curva seis. - duas décimas na curva oito."],
    ["Onde perdes: - 0,3 s na curva 6", "Onde perdes: - três décimas na curva seis"],
    ["Curva 6: - 0,3 s", "Curva seis: menos três décimas"],
    ["9A: - 0,3 s", "nove A: menos três décimas"],
    ["(- 0,3 s)", "(menos três décimas)"],
    ["±0,1 s", "mais ou menos uma décima"],
  ]);
  casos("pt-BR", [["+0,370 s", "mais trezentos e setenta milésimos"], ["0,1 s", "um décimo"], ["0,2 s", "dois décimos"], ["Baixou de 0,3 para 0,1 s", "Baixou de três décimos para um décimo"]]);
  casos("es-ES", [
    ["+0,370 s", "más trescientas setenta milésimas"],
    ["0,1 s", "una décima"],
    ["0,021 s", "veintiuna milésimas"],
    ["unos 0,2 segundos por vuelta", "unas dos décimas por vuelta"],
    ["unos 0,1 segundos por vuelta", "unos cero coma uno segundos por vuelta"],
  ]);
  casos("en-GB", [
    ["+0.370 s", "plus three hundred and seventy thousandths"],
    ["-0.1 s", "minus one tenth"],
    ["0.4 seconds to find", "four tenths to find"],
    ["1.225 s", "one point two two five seconds"],
  ]);
});

test("inteiros, unidades e género", () => {
  casos("pt-PT", [
    ["2678 m", "dois mil seiscentos e setenta e oito metros"],
    ["2.678 m", "dois mil seiscentos e setenta e oito metros"],
    ["2.678 metros", "dois mil seiscentos e setenta e oito metros"],
    // Sozinho, com ponto, tanto pode ser um tempo como milhares: diz-se o ponto.
    ["fizeste 58.204 na volta 3", "fizeste cinquenta e oito ponto duzentos e quatro na volta três"],
    ["100 metros", "cem metros"],
    ["1 km", "um quilómetro"],
    ["45 °C", "quarenta e cinco graus"],
    ["-2 ºC", "menos dois graus"],
    ["3 %", "três por cento"],
    ["1,8% por volta", "um vírgula oito por cento por volta"],
    ["24,3 psi", "vinte e quatro vírgula três psi"],
    ["10 kg", "dez quilos"],
    ["6 bar", "seis bar"],
    ["volta 2", "volta dois"],
    ["voltas 1, 2 e 21", "voltas um, dois e vinte e um"],
    ["curva 7", "curva sete"],
    ["2 voltas", "duas voltas"],
    ["21 voltas", "vinte e uma voltas"],
    ["1 ou 2 voltas", "uma ou duas voltas"],
    ["as 2 melhores voltas", "as duas melhores voltas"],
    ["2 segundos", "dois segundos"],
    ["Sessão terminada: 3 voltas, 1 conta para a melhor volta.", "Sessão terminada: três voltas, uma conta para a melhor volta."],
    ["2 de 5", "dois de cinco"],
    ["2/5 voltas", "duas de cinco voltas"],
    ["2 das 12 voltas", "duas das doze voltas"],
    ["50/50", "cinquenta, cinquenta"],
    ["1-2-3", "um, dois, três"],
    ["10-15 metros", "dez a quinze metros"],
    ["2026", "dois mil e vinte e seis"],
    ["trava nos 100, em 3.ª, 90 km/h no meio", "trava nos cem, em terceira, noventa quilómetros por hora no meio"],
    ["24h", "vinte e quatro horas"],
    ["2x20 voltas", "duas vezes vinte voltas"],
    // A etiqueta de uma lista ("curvas 1, 2") perde para o nome a seguir ao número.
    ["Perdes 3 décimas na curva 6 e 2 décimas na curva 9.", "Perdes três décimas na curva seis e duas décimas na curva nove."],
    ["Na curva 1, 1 décima; na curva 2, 2 décimas.", "Na curva um, uma décima; na curva dois, duas décimas."],
    ["Na volta 5 e 2 voltas depois", "Na volta cinco e duas voltas depois"],
    ["nas curvas 1 e 2 das últimas voltas", "nas curvas um e dois das últimas voltas"],
    ["nas voltas 1 e 2 seguidas", "nas voltas um e dois seguidas"],
    ["Faz 2 séries de 10 voltas", "Faz duas séries de dez voltas"],
    ["As 2 chicanes, 1 tarefa e 2 asas", "As duas chicanes, uma tarefa e duas asas"],
    ["Das 8 voltas, 2 foram invalidadas e 1 foi válida.", "Das oito voltas, duas foram invalidadas e uma foi válida."],
    ["A volta 3 foi má, a 2 foi boa.", "A volta três foi má, a dois foi boa."],
    ["chegas a 200 de entrada", "chegas a duzentos de entrada"],
  ]);
  casos("es-ES", [
    ["21 vueltas", "veintiuna vueltas"],
    ["la vuelta 21", "la vuelta veintiuno"],
    ["1 minuto", "un minuto"],
    ["21 m", "veintiún metros"],
    ["31 metros", "treinta y un metros"],
    ["1 vuelta, 1 cuenta para la mejor vuelta", "una vuelta, una cuenta para la mejor vuelta"],
    ["en 3.ª", "en tercera"],
    ["1er puesto", "primer puesto"],
    ["1 de las 12 vueltas", "una de las doce vueltas"],
    ["Pierdes 3 décimas en la curva 6 y 1 décima en la curva 9", "Pierdes tres décimas en la curva seis y una décima en la curva nueve"],
    ["1 serie, 1 tanda y 21 tareas", "una serie, una tanda y veintiuna tareas"],
    // Antes de um nome que não está nas listas nunca é "uno".
    ["1 ajuste, 1 error y 21 toques", "un ajuste, un error y veintiún toques"],
    ["solo 1 fue válida", "solo una fue válida"],
    ["1 de cada 3, 1 más, 1 o 2 ajustes", "uno de cada tres, uno más, uno o dos ajustes"],
    ["la 1 perdió, el piloto 1 mejora", "la uno perdió, el piloto uno mejora"],
    ["En el 3.º sector y en el 1º intento", "En el tercer sector y en el primer intento"],
    ["quedaste 3.º en la 1.ª", "quedaste tercero en la primera"],
    ["La 21.ª vuelta, 21.º puesto", "La veintiuna vuelta, veintiún puesto"],
  ]);
  casos("en-GB", [
    ["2,678 m", "two thousand six hundred and seventy-eight metres"],
    ["126 km/h", "one hundred and twenty-six kilometres an hour"],
    ["3rd gear", "third gear"],
    ["in 2026", "in twenty twenty-six"],
    ["2026 m", "two thousand and twenty-six metres"],
    ["1 lap", "one lap"],
  ]);
});

test("unidades coladas ao número: o valor inteiro, nas 4 línguas", () => {
  casos("pt-PT", [
    ["24,5psi", "vinte e quatro vírgula cinco psi"],
    ["24psi e 24,3PSI", "vinte e quatro psi e vinte e quatro vírgula três psi"],
    ["2,5bar", "dois vírgula cinco bar"],
    ["11.500rpm", "onze mil e quinhentas rpm"],
    ["4,2G na curva 9", "quatro vírgula dois G na curva nove"],
    ["12Nm, 110kPa e 112mph", "doze newton-metros, cento e dez quilopascais e cento e doze milhas por hora"],
    // Sem o símbolo certo, com decimais ou sinal, "º" são graus.
    ["Camber de -3,5º atrás e -3º à frente", "Camber de menos três vírgula cinco graus atrás e menos três graus à frente"],
    ["20m-30m", "vinte a trinta metros"],
    ["20m–30m", "vinte a trinta metros"],
    ["20%-30%", "vinte a trinta por cento"],
    ["20m-30cm", "vinte metros-trinta centímetros"],
  ]);
  casos("pt-BR", [["24,5psi", "vinte e quatro vírgula cinco psi"], ["11.500rpm", "onze mil e quinhentas rpm"]]);
  casos("es-ES", [
    ["2,5bar y 24,5psi", "dos coma cinco bar y veinticuatro coma cinco psi"],
    ["4,2G", "cuatro coma dos G"],
    ["-3,5º", "menos tres coma cinco grados"],
  ]);
  casos("en-GB", [
    ["Rear pressures up 0.2psi to 24.5psi.", "Rear pressures up zero point two psi to twenty-four point five psi."],
    ["0.2-0.3psi", "zero point two to zero point three psi"],
    ["126 Km/h, 45mph, 4.2G, 12Nm", "one hundred and twenty-six kilometres an hour, forty-five miles an hour, four point two G, twelve newton metres"],
  ]);
});

test("a energia da bateria (MJ), nas 4 línguas", () => {
  casos("pt-PT", [
    ["Numa volta típica gastas 3,4 MJ de bateria e recuperas 2,9.", "Numa volta típica gastas três vírgula quatro megajoules de bateria e recuperas dois vírgula nove."],
    ["1 MJ", "um megajoule"],
    ["2MJ", "dois megajoules"],
  ]);
  casos("pt-BR", [["Você gasta 3,4 MJ de bateria.", "Você gasta três vírgula quatro megajoules de bateria."]]);
  casos("es-ES", [["Gastas 3,4 MJ de batería; ella, 1 MJ.", "Gastas tres coma cuatro megajulios de batería; ella, un megajulio."]]);
  casos("en-GB", [["You spend 3.4 MJ of battery, then 1 MJ.", "You spend three point four megajoules of battery, then one megajoule."]]);
});

test("milhares com espaço: um só número, só com unidade ou nome e sem etiqueta antes", () => {
  for (const espaco of [" ", "\u00a0", "\u202f"]) {
    casos("pt-PT", ([
      ["2 678 m", "dois mil seiscentos e setenta e oito metros"],
      ["trava aos 1 000 metros", "trava aos mil metros"],
      ["reduz às 11 500 rpm", "reduz às onze mil e quinhentas rpm"],
      ["10 000 voltas", "dez mil voltas"],
      ["entre 1 486 e 1 520 m", "entre mil quatrocentos e oitenta e seis e mil quinhentos e vinte metros"],
      ["T6 2 678 m", "T seis, dois mil seiscentos e setenta e oito metros"],
      // Dois números: continuam dois.
      ["T9 042 m", "T nove, zero quarenta e dois metros"],
      ["curva 1 0,3 s", "curva um, três décimas"],
      ["volta 4 100 metros", "volta quatro, cem metros"],
      ["nas curvas 1 e 2 100 m antes", "nas curvas um e dois, cem metros antes"],
      ["3 200", "três, duzentos"],
    ] as [string, string][]).map(([a, b]) => [a.replace(/(\d) (?=\d{3})/g, `$1${espaco}`), b]));
  }
  casos("es-ES", [["frenas a los 1 486 m", "frenas a los mil cuatrocientos ochenta y seis metros"]]);
  casos("en-GB", [["in turn 6 126 km/h", "in turn six, one hundred and twenty-six kilometres an hour"], ["lap 2 200 m", "lap two, two hundred metres"]]);
});

test("frações: medidas, não contagens", () => {
  casos("pt-PT", [
    ["3/4 de acelerador", "três quartos de acelerador"],
    ["acelerador a 3/4.", "acelerador a três quartos."],
    ["1/2 volta, 1/2 segundo e 1/4 volta", "meia volta, meio segundo e um quarto de volta"],
    ["a 1/2 da reta e 2/3 da curva", "a metade da reta e dois terços da curva"],
    ["1/2 a 3/4 de travão", "meio a três quartos de travão"],
    // Voltas feitas e coisas com número.
    ["3/4 voltas", "três de quatro voltas"],
    ["as curvas 3/4 da pista", "as curvas três de quatro da pista"],
    ["série 1/3 da sessão", "série um de três da sessão"],
  ]);
  casos("pt-BR", [["1/2 décimo", "meio décimo"]]);
  casos("es-ES", [["3/4 de gas", "tres cuartos de gas"], ["1/2 vuelta", "media vuelta"], ["1/2 de la recta", "la mitad de la recta"], ["3/4 vueltas", "tres de cuatro vueltas"]]);
  casos("en-GB", [
    ["1/2 a tenth", "half a tenth"],
    ["at 3/4 throttle", "at three quarters throttle"],
    ["2/3 of the lap", "two thirds of the lap"],
    ["1/2 laps", "one of two laps"],
    ["turns 3/4 of the track", "turns three of four of the track"],
  ]);
});

test("siglas: a letra e o número, separados do número que vem a seguir", () => {
  casos("pt-PT", [
    ["T8, P3 e 9A", "T oito, P três e nove A"],
    ["F1 e F2", "F um e F dois"],
    ["S1/S2/S3", "S um, S dois, S três"],
    ["S1 28,1 s", "S um, vinte e oito vírgula um segundos"],
  ]);
  // Sem a vírgula ouvia-se "T novecientos cuarenta y dos" (medido).
  casos("es-ES", [["en la T9 0,042 s más", "en la T nueve, cuarenta y dos milésimas más"]]);
});

test("o que não se reconhece fica como está", () => {
  for (const t of ["", "Boa sessão, sem números.", "a regra B1.6.3a", "1234567890123", "a1b2c3d4", "± – − : km/h % °C", "\ud800 x", "1.6.3a", "24,5xyz", "24.5xyz", "0,2-0,3xyz"]) {
    // Inteiro ou nada: nunca metade por palavras e metade em algarismos.
    for (const l of ["pt-PT", "pt-BR", "es-ES", "en-GB"]) assert.equal(textoFalado(t, l), t);
  }
  // Língua sem números por palavras: o texto inteiro.
  assert.equal(textoFalado("1:35,306", "fr-FR"), "1:35,306");
  assert.equal(textoFalado("volta 2", "__proto__"), "volta 2");
  // País sem entrada própria: a mesma língua.
  assert.equal(textoFalado("1:35.306", "en-US"), "one minute thirty-five point three zero six");
});

test("a pontuação à volta do número não muda o que se diz nem se perde", () => {
  for (const n of ["1:44,373", "+0,370 s", "126 km/h", "0,2 segundos", "45 °C", "3 %", "T8", "9A", "3.ª", "21", "24,3", "2.678 m", "1-2-3"]) {
    const dito = textoFalado(n, "pt-PT");
    assert.doesNotMatch(dito, /\d/, n);
    for (const p of [".", ",", ":", ";", "!", "?", "…", ")", "\"", ". Depois", ": depois", ", depois"]) {
      assert.equal(textoFalado(`(${n}${p}`, "pt-PT"), `(${dito}${p}`, n + p);
    }
  }
});

test("os números dizem-se como nas frases gravadas da app (as 4 línguas)", () => {
  // Catálogo: curva N (isolado), N voltas (feminino) e N km/h (masculino).
  let vistos = 0;
  for (const l of ["pt-PT", "pt-BR", "es-ES", "en-GB"]) {
    const yaml = readFileSync(new URL(`../../../agent/voice/catalog/${l}.yaml`, import.meta.url), "utf8");
    const nome = { "pt-PT": "voltas", "pt-BR": "voltas", "es-ES": "vueltas", "en-GB": "laps" }[l];
    for (const m of yaml.matchAll(/id: (corner|summary\.laps|speed\.apex)\.(\d+), tipo: \w+, texto: "([^"]+)"/g)) {
      const [, id, n, texto] = m;
      if (id === "summary.laps" && n === "1") continue;
      const escrito = id === "corner" ? `${texto.split(" ")[0]} ${n},` : id === "summary.laps" ? `${n} ${nome},` : `${n} km/h`;
      const dito = textoFalado(escrito, l);
      if (id === "speed.apex") assert.ok(texto.includes(dito), `${l}: ${escrito} → ${dito} (${texto})`);
      else assert.equal(dito, texto, `${l}: ${escrito}`);
      vistos++;
    }
  }
  assert.ok(vistos > 500, `só ${vistos} frases do catálogo`);
});

test("teto do texto falado: nunca passa nem perde texto", () => {
  const frase = "Na curva 6 perdes +0,370 s, com 126 km/h. ";
  const texto = frase.repeat(14).trim();
  assert.ok(texto.length <= 600 && textoFalado(texto, "pt-PT").length > 1000);
  const dito = textoFalado(texto, "pt-PT", 1000);
  assert.ok(dito.length <= 1000 && dito.length > 900, String(dito.length));
  assert.ok(dito.startsWith("Na curva seis perdes mais trezentas e setenta milésimas"));
  assert.ok(dito.endsWith(texto.slice(-10)), "as últimas ficam como estavam");
  assert.equal(dito.split("perdes").length, texto.split("perdes").length);
  // Partir o texto para caber não separa o sinal da curva.
  const listas = `T6: - 0,271 s. ${frase.repeat(13)}`.trim();
  assert.ok(textoFalado(listas, "pt-PT").length > 1000);
  assert.ok(textoFalado(listas, "pt-PT", 1000).startsWith("T seis: menos duzentas e setenta e uma milésimas. "));
});

test("artigo antes do tempo: nunca \"um um minuto\" (soa a gago)", () => {
  casos("pt-PT", [
    ["Fizeste um 1:44,420 na volta 3.", "Fizeste um minuto e quarenta e quatro vírgula quatrocentos e vinte na volta três."],
    ["Ficaste num 1:33,017.", "Ficaste num minuto e trinta e três vírgula zero dezassete."],
    ["Um 1:45 é possível.", "Um minuto e quarenta e cinco segundos é possível."],
    ["Num 2:03,045 bem feito", "Em dois minutos e três vírgula zero quarenta e cinco bem feito"],
    ["fizeste um 58,204", "fizeste um cinquenta e oito vírgula duzentos e quatro"],
    ["algum 1:44,420", "algum um minuto e quarenta e quatro vírgula quatrocentos e vinte"],
  ]);
  casos("pt-BR", [["Fez um 1:44,420.", "Fez um minuto e quarenta e quatro vírgula quatrocentos e vinte."]]);
  casos("es-ES", [["Hiciste un 1:44,420.", "Hiciste un minuto y cuarenta y cuatro coma cuatrocientos veinte."]]);
});

test("texto estranho: não rebenta, não demora e nunca passa do teto", () => {
  const pecas = "0123456789:,.+-−–±/ªº°%xXhmsSTk\u00a0 \n'\"()ñé😀\ud800\u0301".split("");
  let semente = 7;
  const acaso = (n: number) => (semente = (semente * 48271) % 2147483647) % n;
  const textos = ["1".repeat(600), "1:".repeat(300), "1-".repeat(300), "+".repeat(600), "0,".repeat(300), "a1".repeat(300), "1 e ".repeat(150), " ".repeat(600), "1º".repeat(300)];
  for (let i = 0; i < 3000; i++) textos.push(Array.from({ length: 1 + acaso(60) }, () => pecas[acaso(pecas.length)]).join(""));
  for (let i = 0; i < 40; i++) textos.push(Array.from({ length: 600 }, () => pecas[acaso(pecas.length)]).join(""));
  const t0 = performance.now();
  for (const t of textos) {
    for (const l of ["pt-PT", "es-ES", "en-GB"]) {
      const dito = textoFalado(t, l, 1000);
      assert.ok(dito.length <= 1000);
      assert.doesNotMatch(dito, /undefined|null|NaN|\[object/);
    }
  }
  assert.ok(performance.now() - t0 < 15_000, "demorou demais");
});

test("o que a app já manda por palavras passa sem mudar, nas 4 línguas", () => {
  const ler = (f: string) => JSON.parse(readFileSync(new URL(`../../../${f}`, import.meta.url), "utf8"));
  // Os textos que a app manda mesmo: o teste em Rust (para_voz.rs) usa o mesmo ficheiro.
  const app = ler("docs/localizacao/tempos-ditos.json").app as Record<string, [string, string][]>;
  const tres = { "pt-PT": "três", "pt-BR": "três", "es-ES": "tres", "en-GB": "three" } as Record<string, string>;
  assert.deepEqual(Object.keys(app), Object.keys(tres));
  for (const [lingua, lista] of Object.entries(app)) {
    let iguais = 0;
    for (const [, dito] of lista) {
      // Os inteiros soltos ("a volta 3") a app deixa-os em algarismos: só esses mudam.
      const esperado = dito.replace(/(?<=\s)3(?=[:,.\s])/g, tres[lingua]);
      assert.doesNotMatch(esperado, /\d/, dito);
      assert.equal(textoFalado(dito, lingua), esperado);
      if (esperado === dito) iguais++;
    }
    assert.ok(iguais >= 5, `${lingua}: ${iguais}`);

    // Todos os tempos de volta que a app diz (as palavras dos pedaços gravados, que o teste em
    // Rust confirma serem as da voz gerada) e as diferenças até 3 s.
    const frases = ler(`agent/voice/${lingua}/manifest.json`).frases as Record<string, { texto: string }>;
    const texto = (id: string) => frases[id].texto;
    let tempos = 0;
    for (let min = 0; min <= 9; min++) {
      for (let s = 0; s < 60; s++) {
        for (let d = 0; d <= 9; d++) {
          const t = [...(min ? [texto(`time.min.${min}`)] : []), texto(`time.sec.${s}`), texto(`time.end.${d}`)].join(" ");
          assert.equal(textoFalado(t, lingua), t);
          tempos++;
        }
      }
    }
    assert.equal(tempos, 6000);
    for (let d = 1; d <= 30; d++) assert.equal(textoFalado(texto(`duel.gain.${d}`), lingua), texto(`duel.gain.${d}`));
  }
});
