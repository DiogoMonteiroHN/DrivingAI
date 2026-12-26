// Conversa por voz do debrief: as frases fixas (ditas sem IA) e os números por palavras que a
// IA não pode dizer, nas 4 línguas (contrato: docs/CHAMADA.md, 2.2 e 2.4). Sem rede.
// Ao piloto diz-se "conversa", nunca "chamada", "ligar" ou "desligar".

import { textoFalado } from "../voz/falado.ts";
import type { FimServidor, Lingua } from "./chamada-tipos.ts";

export type FrasesFixas = {
  /** A conversa caiu e o piloto voltou. */
  retomar: string;
  silencio1: string;
  silencio2: string;
  minuto: string;
  sem_numero: string;
  registado: string;
  falha: string;
  /** Junta-se a uma decisão com um número que o piloto disse. */
  dito_por_ti: string;
  despedida: Record<FimServidor, string>;
};

export const FRASES: Record<Lingua, FrasesFixas> = {
  "pt-PT": {
    retomar: "Estou de volta. Continuamos onde ficámos?",
    silencio1: "Estou aqui, quando quiseres.",
    silencio2: "Continuas aí? Se não disseres nada, ficamos por aqui.",
    minuto: "Falta cerca de um minuto para acabarmos.",
    sem_numero: "Não te consigo confirmar esse número.",
    registado: "Fica registado.",
    falha: "Perdi a ligação aos dados, repete.",
    dito_por_ti: "(dito por ti)",
    despedida: {
      despedida: "Até à próxima.",
      prazo: "O nosso tempo acabou. As decisões ficam no debrief.",
      respostas: "Por hoje já temos muito para trabalhar. Podes continuar por escrito no debrief.",
      interruptor: "Tenho de parar a nossa conversa. Podes continuar por escrito no debrief.",
      falhas: "Fiquei sem ligação aos dados. Ficamos por aqui, e podes continuar por escrito no debrief.",
      silencio: "Parece que já não estás aí. Ficamos por aqui, até à próxima.",
    },
  },
  "pt-BR": {
    retomar: "Estou de volta. Continuamos de onde paramos?",
    silencio1: "Estou aqui, quando você quiser.",
    silencio2: "Você continua aí? Se não disser nada, ficamos por aqui.",
    minuto: "Falta cerca de um minuto para terminarmos.",
    sem_numero: "Não consigo confirmar esse número para você.",
    registado: "Está registrado.",
    falha: "Perdi a conexão com os dados, repete.",
    dito_por_ti: "(dito por você)",
    despedida: {
      despedida: "Até a próxima.",
      prazo: "Nosso tempo acabou. As decisões ficam no debrief.",
      respostas: "Por hoje já temos bastante para trabalhar. Você pode continuar por escrito no debrief.",
      interruptor: "Preciso parar a nossa conversa. Você pode continuar por escrito no debrief.",
      falhas: "Fiquei sem conexão com os dados. Ficamos por aqui, e você pode continuar por escrito no debrief.",
      silencio: "Parece que você já não está aí. Ficamos por aqui, até a próxima.",
    },
  },
  "es-ES": {
    retomar: "Estoy de vuelta. ¿Seguimos donde lo dejamos?",
    silencio1: "Estoy aquí, cuando quieras.",
    silencio2: "¿Sigues ahí? Si no dices nada, lo dejamos aquí.",
    minuto: "Queda más o menos un minuto para terminar.",
    sem_numero: "No te puedo confirmar ese número.",
    registado: "Queda registrado.",
    falha: "He perdido la conexión con los datos, repite.",
    dito_por_ti: "(dicho por ti)",
    despedida: {
      despedida: "Hasta la próxima.",
      prazo: "Se nos ha acabado el tiempo. Las decisiones quedan en el debrief.",
      respostas: "Por hoy ya tenemos mucho para trabajar. Puedes seguir por escrito en el debrief.",
      interruptor: "Tengo que parar nuestra conversación. Puedes seguir por escrito en el debrief.",
      falhas: "Me he quedado sin conexión con los datos. Lo dejamos aquí, y puedes seguir por escrito en el debrief.",
      silencio: "Parece que ya no estás ahí. Lo dejamos aquí, hasta la próxima.",
    },
  },
  "en-GB": {
    retomar: "I'm back. Shall we pick up where we left off?",
    silencio1: "I'm here, whenever you're ready.",
    silencio2: "Are you still there? If you say nothing, we'll leave it here.",
    minuto: "We have about a minute left.",
    sem_numero: "I can't confirm that number for you.",
    registado: "Noted.",
    falha: "I lost the connection to the data, say that again.",
    dito_por_ti: "(as you said)",
    despedida: {
      despedida: "See you next time.",
      prazo: "Our time is up. The decisions are in the debrief.",
      respostas: "We have plenty to work on for today. You can carry on in writing in the debrief.",
      interruptor: "I have to stop our conversation. You can carry on in writing in the debrief.",
      falhas: "I've lost the connection to the data. We'll leave it here, and you can carry on in writing in the debrief.",
      silencio: "It seems you're no longer there. We'll leave it here, see you next time.",
    },
  },
};

// ---- Números por palavras ---------------------------------------------------------------
// Procuram-se sem acentos, em minúsculas e só com espaços simples (ver `temNumero`), sempre nas
// 4 línguas: a IA também pode falar noutra. De dois para cima, zero, metades, dobros, pares,
// ordinais, dúzias e a vírgula falada. Passam "um", "uma", "primeiro" e os plurais sem número
// ("segundos", "décimas"). "Um" só cai quando é uma medida ("um minuto") ou o nome de uma volta
// ou curva ("na curva um", mas não "na curva um pouco tarde"). "Metade" passa quando é o sítio
// da curva ("a mitad de curva"). Na dúvida, cai: perde-se uma frase, não se diz um número inventado.

/** `usos`: o que nessa língua não é um número, também das listas das outras ("tens", "once"):
 *  tira-se antes de procurar. */
type Numeros = { palavras: RegExp; usos: RegExp };

const inteiras = (partes: string[]) => new RegExp(`(?<!\\p{L})(?:${partes.join("|")})(?!\\p{L})`, "u");

const PT: Numeros = {
  palavras: inteiras([
    "zero|dois|duas|tres|quatro|cinco|seis|sete|oito|nove|dez|onze|doze|treze|catorze|quatorze|quinze|dez[ae]sseis|dez[ae]ssete|dezoito|dez[ae]nove",
    "vinte|trinta|quarenta|cinquenta|sessenta|setenta|oitenta|noventa|cem|cento|(?:duz|trez|quinh|quatroc|seisc|setec|oitoc|novec)ent[oa]s",
    "mil|milhar(?:es)?|[mb]ilh(?:ao|oes)|bili(?:ao|oes)|duzias?|(?:dez|quinz|vint|trint|cent)enas?|par de|virgula|um ponto um",
    "segundo|segundas?|terceir[oa]s?|quart[oa]s?|quint[oa]s?|sext[oa]s?|setim[oa]s?|oitav[oa]s?|non[oa]s?|decim[oa]|\\p{L}+gesim[oa]s?|centesim[oa]|milesim[oa]",
    "metades|metade(?! d[ae] curva(?!\\p{L}))|dobro|dobrou|dupl[oa]|duplicou|triplo|triplicou|quadruplo|tercos?|terca parte|amb[oa]s",
    // "Minuto e meio", mas não "no início e meio da reta" nem "é meio arriscado" (ver `temNumero`).
    "e mei[oa](?! d[ao]s?(?!\\p{L}))",
    "mei[oa][ -](?:segundo|minuto|volta|hora|quilo|litro|grau|metro|duzia|por cento)",
    "uma? (?:minuto|hora|quilo|litro|grau|metro|quilometro|por cento)",
    "(?:voltas?|curvas?|set?or(?:es)?|mudanca|marcha|posicao|lugar|nivel|modo|mapa|numero) um(?= ?(?:$|[^\\p{L} ]|(?:eh?|ou|foi|era|esta|ficou|(?:perd|ganh|trav|frei)\\p{L}*)(?!\\p{L})))",
  ]),
  // "Segundo os dados" é uma preposição; "foste o segundo a passar", não.
  usos: /(?<!\p{L})(?:cada segundo|dos|tens)(?!\p{L})|(?<!(?<!\p{L})(?:o|no|do|ao|pelo|em|um|meu|teu|seu|este|esse|aquele) |\p{L})segundo(?= (?:[oa]s?|consta)(?!\p{L}))/gu,
};

const ES: Numeros = {
  palavras: inteiras([
    "cero|dos|tres|cuatro|cinco|seis|siete|ocho|nueve|diez|once|doce|trece|catorce|quince|dieci(?:seis|siete|ocho|nueve)|veint(?:e|i\\p{L}+)",
    "treinta|cuarenta|cincuenta|sesenta|setenta|ochenta|noventa|cien|ciento|(?:dosc|tresc|cuatroc|quin|seisc|setec|ochoc|novec)ient[oa]s",
    "mil|miles|mill(?:on|ones)|docenas?|(?:dec|quinc|veint|treint|cent)enas?|centenar(?:es)?|par de|un[oa] coma|uno punto uno",
    "segund[oa]|segundas|tercer|tercer[oa]s?|cuart[oa]s?|quint[oa]s?|sext[oa]s?|septim[oa]s?|octav[oa]s?|noven[oa]s?|decim[oa]|\\p{L}+(?:decim|gesim)[oa]s?|centesim[oa]|milesim[oa]",
    "mitades|mitad(?! de (?:la )?curva(?!\\p{L}))|doble|triple|cuadruple|duplico|triplico|tercios?|amb[oa]s",
    "y medi[oa](?! de(?:l| la)(?!\\p{L}))",
    "medi[oa][ -](?:segundo|minuto|vuelta|hora|kilo|litro|grado|metro|docena|por ciento)",
    "un[oa]? (?:minuto|hora|kilo|litro|grado|metro|kilometro|por ciento)",
    "(?:vueltas?|curvas?|sector(?:es)?|marcha|posicion|puesto|nivel|modo|mapa|numero) uno",
  ]),
  usos: /(?<!\p{L})(?:cada segundo|ten)(?!\p{L})/gu,
};

const EN: Numeros = {
  palavras: inteiras([
    "zero|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|(?:thir|four|fif|six|seven|eigh|nine)teen|(?:twen|thir|for|fif|six|seven|eigh|nine)ty",
    "tens|hundreds?|thousands?|millions?|billions?|dozens?|couple|pair of|one point (?:one|oh)",
    "second|thirds?|fourths?|fifths?|sixths?|sevenths?|eighths?|ninths?|tenth|elevenths?|twelfths?|\\p{L}+t(?:een|ie)ths?|hundredth|thousandth",
    "half|halves|halved|quarters?|twice|thrice|doubled?|tripled?|quadrupled?|both|(?:two|three|four|five|six|seven|eight|nine|ten|hundred)fold",
    "(?:an?|one) (?:minute|hour|kilo|lit(?:re|er)|degree|(?:kilo)?met(?:re|er)|per ?cent)",
    "(?:laps?|turns?|corners?|sectors?|gear|position|level|mode|map|number) one",
  ]),
  usos: /(?<!\p{L})(?:(?:every|each|split) second|double[- ]check|once|miles)(?!\p{L})/gu,
};

const NUMEROS: Record<Lingua, Numeros> = { "pt-PT": PT, "pt-BR": PT, "es-ES": ES, "en-GB": EN };

/** O texto diz algum número: algarismos (de qualquer escrita), numeração romana ou por palavras,
 *  em qualquer das 4 línguas. `lingua` é a da conversa. */
export function temNumero(texto: string, lingua: Lingua): boolean {
  if (/\p{N}|(?<!\p{L})[IVX]{2,}(?!\p{L})/u.test(texto)) return true;
  // "É" não é "e": "é meio arriscado" passa, "minuto e meio" não.
  const t = texto.normalize("NFC").replace(/(?<!\p{L})é(?!\p{L})/giu, "eh").normalize("NFKD").replace(/\p{M}/gu, "")
    .toLowerCase().replace(/\p{Pd}/gu, "-").replace(/\s+/g, " ").trim().replace(NUMEROS[lingua].usos, " ");
  return [PT, ES, EN].some((l) => l.palavras.test(t));
}

// ---- Os números que o piloto disse ---------------------------------------------------------

/** O que fica no meio de um número dito ("um minuto e trinta vírgula cinco", "twenty-one"). */
const LIGAM = /^(?:e|y|and|virgula|coma|ponto|punto|point|minut[oe]s?|segundos|seconds|\p{Pd})$/u;
/** Só são um número com a palavra do lado: "um metro", "meia volta", "curva um". */
const PEQUENOS = /^(?:uma?|un[ao]?|one|mei[oa]|medi[oa])$/;
/** Sem acentos nem género: "duas" é "dois" e "quarta" é "quarto". */
const chave = (p: string) =>
  p.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase().replace(/^duas$/, "dois").replace(/^uma$/, "um").replace(/un[oa]$/, "un").replace(/a(s?)$/, "o$1");

/** As palavras do texto como se diz, e onde está cada número: "1:30" e "um e trinta" dão "um trinta". */
function numeros(texto: string, lingua: Lingua): { palavras: string[]; achados: { numero: string; onde: number[] }[] } {
  const palavras = textoFalado(texto, lingua).normalize("NFC").match(/[\p{L}\p{N}]+|[^\s]/gu) ?? [];
  const chaves = palavras.map(chave);
  const grupos: number[][] = [];
  let seguido = false;
  palavras.forEach((p, i) => {
    if (seguido && LIGAM.test(chaves[i])) return;
    const numero = PEQUENOS.test(chaves[i]) || temNumero(p, lingua);
    if (numero && seguido) grupos.at(-1)!.push(i);
    else if (numero) grupos.push([i]);
    seguido = numero;
  });
  const achados = grupos.flatMap((onde) => {
    const [i] = onde;
    if (onde.length > 1 || !PEQUENOS.test(chaves[i])) return [{ numero: onde.map((x) => chaves[x]).join(" "), onde }];
    const par = [[i, i + 1], [i - 1, i]].find(([a, b]) => palavras[a] && palavras[b] && temNumero(`${palavras[a]} ${palavras[b]}`, lingua));
    return par ? [{ numero: par.map((x) => chaves[x]).join(" "), onde }] : [];
  });
  return { palavras, achados };
}

/** Todos os números de `texto` foram ditos, inteiros, numa das `falas`. */
export function numerosDitos(texto: string, falas: string[], lingua: Lingua): boolean {
  const ditos = new Set(falas.flatMap((f) => numeros(f, lingua).achados.map((a) => a.numero)));
  const { palavras, achados } = numeros(texto, lingua);
  for (const a of achados) if (ditos.has(a.numero)) for (const i of a.onde) palavras[i] = ",";
  return !temNumero(palavras.join(" "), lingua);
}
