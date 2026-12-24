// node --experimental-strip-types --test supabase/functions/_shared/chamada-frases.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { textoFalado } from "../voz/falado.ts";
import { FRASES, temNumero } from "./chamada-frases.ts";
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

test("frases fixas: as 4 línguas completas, sem números e sem falar de telefone", () => {
  const telefone = /chamada|desliga|\bliga[rs]?(?!\p{L})|llamada|colgar|\bcall\b|hang up|phone/iu;
  for (const l of LINGUAS) {
    const { despedida, ...outras } = FRASES[l];
    for (const f of [...Object.values(outras), ...Object.values(despedida)]) {
      assert.ok(f.trim() && f.length < 160, `${l}: ${f}`);
      assert.doesNotMatch(f, telefone);
      assert.doesNotMatch(f, /[\p{N}<>[\]]/u);
    }
    assert.deepEqual(Object.keys(despedida).sort(), ["despedida", "falhas", "interruptor", "prazo", "respostas", "silencio"]);
  }
  assert.equal(FRASES["pt-PT"].falha, "Perdi a ligação aos dados, repete.");
  assert.equal(FRASES["pt-PT"].sem_numero, "Não te consigo confirmar esse número.");
  assert.equal(FRASES["pt-PT"].registado, "Fica registado.");
  assert.equal(FRASES["pt-PT"].despedida.prazo, "O nosso tempo acabou. As decisões ficam no debrief.");
});
