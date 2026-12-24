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
    ["os 0,3 segundos que perdes", "as três décimas que perdes"],
    ["aos 0,3-0,4 s", "às três décimas a quatro décimas"],
    ["uns 0,1 segundos", "uns zero vírgula um segundos"],
    ["uns 1 ms", "uns zero vírgula zero zero um segundos"],
    ["nos primeiros 0,2-0,3 s", "nos primeiros zero vírgula dois a zero vírgula três segundos"],
    ["menos 0,3 s", "menos três décimas"],
    // O travessão não é um sinal.
    ["curva 3 - 0,2 s", "curva três - duas décimas"],
    ["±0,1 s", "mais ou menos uma décima"],
  ]);
  casos("pt-BR", [["+0,370 s", "mais trezentos e setenta milésimos"], ["0,1 s", "um décimo"], ["0,2 s", "dois décimos"]]);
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
  for (const t of ["", "Boa sessão, sem números.", "a regra B1.6.3a", "1234567890123", "a1b2c3d4", "± – − : km/h % °C", "\ud800 x"]) {
    assert.equal(textoFalado(t, "pt-PT"), t);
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
