// node --experimental-strip-types --test supabase/functions/_shared/chamada-frases.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { textoFalado } from "../voz/falado.ts";
import { FRASES, numerosDitos, temNumero } from "./chamada-frases.ts";
import { type Lingua, LINGUAS } from "./chamada-tipos.ts";

const DUAS_DO_PT: Lingua[] = ["pt-PT", "pt-BR"];

function ver(linguas: Lingua[], esperado: boolean, frases: string[]) {
  for (const l of linguas) for (const f of frases) assert.equal(temNumero(f, l), esperado, `${l}: ${f}`);
}

test("algarismos de qualquer escrita e numeração romana: em todas as línguas", () => {
  ver([...LINGUAS], true, ["1:20", "Perdeste 0,3", "a Q2", "P3", "2.ª", "x²", "½", "٣", "１２", "curva IV", "3️⃣"]);
  ver([...LINGUAS], false, ["", "OK", "DRS", "F-A-B", "V"]);
});

test("todos os números que a voz sabe dizer por palavras são apanhados (0 e 2 a 3000, ordinais, tempos)", () => {
  for (const l of LINGUAS) {
    const dito = (x: string) => {
      const f = textoFalado(x, l);
      assert.doesNotMatch(f, /\p{N}/u, `${l}: ${x}`);
      return f;
    };
    for (let n = 0; n <= 3000; n++) if (n !== 1) assert.ok(temNumero(dito(String(n)), l), `${l}: ${n} = ${dito(String(n))}`);
    for (let n = 2; n <= 99; n++) assert.ok(temNumero(dito(l === "en-GB" ? `${n}th` : `${n}.ª`), l), `${l}: ordinal ${n}`);
    const sep = l === "en-GB" ? "." : ",";
    for (const x of [`1:31${sep}400`, `+0${sep}001 s`, `0${sep}1 s`, `1${sep}1%`, "3/4 de volta", "50%"]) assert.ok(temNumero(dito(x), l), `${l}: ${x}`);
    assert.equal(temNumero(dito("1"), l), false);
  }
});

test("um número por palavras noutra língua também cai, em qualquer conversa", () => {
  // O que na língua da conversa quer dizer outra coisa (a frase é nessa língua, passa).
  const outraCoisa: Record<Lingua, string> = { "pt-PT": "dos", "pt-BR": "dos", "es-ES": "ten", "en-GB": "once" };
  for (const conversa of LINGUAS) {
    for (const l of LINGUAS) {
      for (let n = 2; n <= 99; n++) {
        for (const x of [String(n), l === "en-GB" ? `${n}th` : `${n}.ª`]) {
          const dito = textoFalado(x, l);
          assert.equal(temNumero(dito, conversa), dito !== outraCoisa[conversa], `${conversa}: ${dito} (${l})`);
        }
      }
    }
  }
  ver(DUAS_DO_PT, true, ["Sure. You lost three tenths in turn eight because you braked too late.", "Perdiste cuatro décimas.", "Half the race."]);
  ver(["es-ES"], true, ["Perdeste duas décimas.", "You had two penalties.", "Meia volta."]);
  ver(["en-GB"], true, ["Perdeste três décimas.", "Pierdes tres décimas.", "Media vuelta."]);
  ver(DUAS_DO_PT, false, ["Tens de travar mais cedo.", "A frente dos carros.", "Segundo os dados, foi a traseira."]);
});

test("os números que escapavam: metades juntas, coletivos, partes e pares", () => {
  ver(DUAS_DO_PT, true, [
    "Foram , e meia.", "Perdeste minuto e meio nas boxes.", "Gastaste quilo e meio por volta.", "Fizeste uma volta e meia com eles.",
    "Uma quinzena de voltas.", "Uma vintena de voltas.", "Uma trintena de voltas.", "Uma terça parte da corrida.", "Meia-hora.", "Meia‑volta mais tarde.",
    "Tiveste ambas as penalizações ali.", "Ambos os contactos.", "Levaste uma dupla penalização.", "Um ponto um.",
  ]);
  ver(["es-ES"], true, [
    "Fueron , y media.", "Gastaste kilo y medio.", "Perdiste minuto y medio.", "Una veintena de vueltas.", "Una quincena de vueltas.",
    "Uno punto uno.", "Ambas penalizaciones.", "Media-hora.",
  ]);
  ver(["en-GB"], true, ["A twofold increase.", "Threefold wear.", "You took both penalties there.", "One meter later.", "A liter of fuel.", "A kilometer."]);
  ver(DUAS_DO_PT, false, ["No início e meio da reta.", "É meio arriscado.", "O exaustor e o manifold.", "Na terça treinas isso."]);
  ver(["es-ES"], false, ["Al principio y medio de la recta."]);
  ver(["en-GB"], false, ["Unfold it slowly.", "Miles better."]);
});

test("o meio da curva é um sítio, não um número; metade de outra coisa continua a ser", () => {
  ver(["es-ES"], false, [
    "¿Te pasa en la entrada, a mitad de curva o en la salida?", "¿Entrada, mitad de curva o salida?", "Deberías notar que gira mejor en mitad de la curva.",
  ]);
  ver(["pt-BR"], false, ["Acontece na entrada, na metade da curva ou na saída?"]);
  ver(["es-ES"], true, [
    "La mitad de la carrera.", "Pierdes tiempo en la mitad de las curvas.", "La mitad de curvas.", "Las mitades de la curva.",
    "Pierdes la mitad en la curva.", "En mitad de la curva dos.", "En mitad de la curva pierdes tres décimas.",
  ]);
  ver(["pt-BR"], true, ["Você perde tempo na metade das curvas.", "Metade de curvas.", "Metade da corrida.", "Na metade da curva cinco."]);
});

test("português: os números por palavras, de dois para cima", () => {
  ver(DUAS_DO_PT, true, [
    "Tiveste duas penalizações.",
    "Perdeste três décimas.",
    "TRÊS contactos.",
    "Foram vinte e uma voltas.",
    "Um minuto e trinta.",
    "Um vírgula um.",
    "Travas a cem metros.",
    "Gastaste quinhentas e tal gramas.",
    "Mil voltas.",
    "Zero contactos.",
    "Dezasseis ou dezesseis, catorze ou quatorze.",
    "Metade da corrida.",
    "O dobro do desgaste.",
    "O desgaste duplicou.",
    "Um terço da volta.",
    "Uma dúzia de voltas.",
    "Um par de voltas.",
    "Perdeste meio segundo.",
    "Meia volta mais tarde.",
    "Perdeste quase um segundo.",
    "Um quilo de combustível.",
    "Perdeste uma décima.",
    "No segundo stint.",
    "Foste o segundo a passar.",
    "A segunda paragem.",
    "Na terceira volta.",
    "Em quarto lugar.",
    "A décima volta.",
    "A vigésima.",
    "Perdes na curva um.",
    "A volta um foi limpa.",
    "Na curva um, trava mais cedo.",
    "Na curva um perdes tempo.",
  ]);
});

test("português: o que não é um número passa", () => {
  ver(DUAS_DO_PT, false, [
    "Foi uma boa corrida, com um ritmo limpo.",
    "Uma coisa de cada vez.",
    "Primeiro os pneus.",
    "A primeira volta foi limpa.",
    "Ganhas segundos na reta e décimas nas curvas.",
    "Cada segundo conta.",
    "Segundo os dados, a traseira fugiu.",
    "A traseira fugiu, segundo a telemetria.",
    "No meio da curva perdes a frente.",
    "Os médios aguentaram melhor.",
    "Travas na curva um pouco tarde.",
    "A última volta foi a mais rápida.",
    "Os teus dados através das voltas.",
    "Alguns contactos, nenhuma penalização.",
    "Tens a certeza?",
  ]);
});

test("espanhol", () => {
  ver(["es-ES"], true, [
    "Has tenido dos penalizaciones.", "Pierdes tres décimas.", "Veintidós vueltas.", "Dieciséis.", "Once contactos.",
    "Doscientas vueltas.", "Mil metros.", "Uno coma uno.", "La mitad de la carrera.", "El doble.", "Medio segundo.",
    "Media vuelta.", "Casi un segundo.", "Una décima.", "La segunda parada.", "El tercer sector.", "En quinta.",
    "La séptima vuelta.", "Un par de vueltas.", "Una docena.", "En la curva uno.", "Un minuto.", "Cero contactos.",
  ]);
  ver(["es-ES"], false, [
    "Una buena carrera, con un ritmo limpio.", "Primero los neumáticos.", "El primer sector.", "Cada segundo cuenta.",
    "Pierdes décimas en la recta.", "Los medios aguantan más.", "En medio de la curva.", "Según los datos, fue la trasera.",
    "Uno de esos días.", "Ten cuidado con la salida.",
  ]);
});

test("inglês", () => {
  ver(["en-GB"], true, [
    "You had two penalties.", "You lose three tenths.", "Twenty-one laps.", "Fourteen.", "Forty metres.", "A hundred metres.",
    "Half the race.", "The second half.", "Twice the wear.", "It doubled.", "A couple of laps.", "A dozen laps.",
    "Almost a second.", "A tenth.", "The second stop.", "The third sector.", "In fifth.", "The nineteenth lap.",
    "Turn one.", "Lap one was clean.", "One point one.", "A minute.", "Zero contacts.", "A quarter of a lap.",
  ]);
  ver(["en-GB"], false, [
    "One thing at a time.", "First the tyres.", "Your first lap was clean.", "You lose tenths on the straight.",
    "Every second counts.", "Double-check the braking point.", "That one was better.", "Once you brake, stay off the kerb.",
    "The tyres held on often.",
  ]);
});

test("numerosDitos: o mesmo número, escrito ou dito; outro número, ou parte dele, não serve", () => {
  const sim: [Lingua, string, string][] = [
    ["pt-PT", "Baixar de 1:30", "Quero baixar do um e trinta"],
    ["pt-PT", "Baixar de 1:30", "um minuto e trinta segundos"],
    ["pt-PT", "Fazer 1:29,4", "um minuto e vinte e nove vírgula quatro"],
    ["pt-PT", "10 voltas a 1:30", "dez voltas, todas em um e trinta"],
    ["pt-PT", "Ganhar 0,3 s", "quero ganhar três décimas"],
    ["pt-PT", "Travar 1 metro antes", "travo um metro antes"],
    ["pt-PT", "Sair melhor da curva 1", "é a curva um que me custa"],
    ["pt-PT", "Travar meia volta mais tarde", "meia volta mais tarde, pode ser"],
    ["pt-PT", "Rever uma volta", "Vamos a isso."],
    ["pt-BR", "Fazer 14 voltas", "faço quatorze"],
    ["es-ES", "Bajar de 1:30", "quiero bajar del uno treinta"],
    ["en-GB", "Below 1:21", "a one twenty-one"],
  ];
  for (const [l, texto, fala] of sim) assert.equal(numerosDitos(texto, ["Olá.", fala], l), true, `${texto} / ${fala}`);
  const nao: [string, string][] = [
    ["Fazer 20 voltas", "faço vinte e duas"],
    ["Baixar de 1:20", "quero o um vinte e nove"],
    ["Baixar de 1:20", "faço vinte voltas"],
    ["10 voltas a 1:30", "dez voltas"],
    ["Travar 1 metro antes", "uma coisa de cada vez, um segundo"],
    ["Sair melhor da curva 1", "travei uma vez mais tarde"],
    ["Travar meia volta mais tarde", "no meio da curva"],
    ["Um par de voltas a 1:30", "quero o um e trinta"],
    ["Uma terça parte das voltas a 1:30", "quero o um e trinta"],
    ["Fase II a 1:30", "quero o um e trinta"],
  ];
  for (const [texto, fala] of nao) assert.equal(numerosDitos(texto, [fala], "pt-PT"), false, `${texto} / ${fala}`);
});

test("frases fixas: as 4 línguas completas, sem números e sem falar de telefone", () => {
  const telefone = /chamada|desliga|\bliga[rs]?(?!\p{L})|llamada|colgar|\bcall\b|hang up|phone/iu;
  for (const l of LINGUAS) {
    const { despedida, ...outras } = FRASES[l];
    for (const f of [...Object.values(outras), ...Object.values(despedida)]) {
      assert.ok(f.trim() && f.length < 160, `${l}: ${f}`);
      assert.doesNotMatch(f, telefone);
      assert.doesNotMatch(f, /[\p{N}<>[\]]/u);
      // O aviso do minuto é o único com uma medida, e é nosso.
      assert.equal(temNumero(f, l), f === outras.minuto, f);
    }
    assert.deepEqual(Object.keys(despedida).sort(), ["despedida", "falhas", "interruptor", "prazo", "respostas", "silencio"]);
  }
  assert.equal(FRASES["pt-PT"].falha, "Perdi a ligação aos dados, repete.");
  assert.equal(FRASES["pt-PT"].sem_numero, "Não te consigo confirmar esse número.");
  assert.equal(FRASES["pt-PT"].registado, "Fica registado.");
  assert.equal(FRASES["pt-PT"].despedida.prazo, "O nosso tempo acabou. As decisões ficam no debrief.");
});
