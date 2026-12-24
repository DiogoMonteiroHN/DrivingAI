// Conversa por voz do debrief: as frases fixas (ditas sem IA) e os números por palavras que a
// IA não pode dizer, nas 4 línguas (contrato: docs/CHAMADA.md, 2.2 e 2.4). Sem rede.
// Ao piloto diz-se "conversa", nunca "chamada", "ligar" ou "desligar".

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
// Procuram-se sem acentos, em minúsculas e só com espaços simples (ver `temNumero`). De dois
// para cima, zero, metades, dobros, ordinais, dúzias e a vírgula falada. Passam "um", "uma",
// "primeiro" e os plurais sem número ("segundos", "décimas"). "Um" só cai quando é uma medida
// ("um minuto") ou o nome de uma volta ou curva ("na curva um", mas não "na curva um pouco
// tarde"). Na dúvida, cai: perde-se uma frase, não se diz um número inventado.

/** `usos`: palavras da lista que ali não são números (tiram-se antes de procurar). */
type Numeros = { palavras: RegExp; usos: RegExp };

const inteiras = (partes: string[]) => new RegExp(`(?<!\\p{L})(?:${partes.join("|")})(?!\\p{L})`, "u");

const PT: Numeros = {
  palavras: inteiras([
    "zero|dois|duas|tres|quatro|cinco|seis|sete|oito|nove|dez|onze|doze|treze|catorze|quatorze|quinze|dez[ae]sseis|dez[ae]ssete|dezoito|dez[ae]nove",
    "vinte|trinta|quarenta|cinquenta|sessenta|setenta|oitenta|noventa|cem|cento|(?:duz|trez|quinh|quatroc|seisc|setec|oitoc|novec)ent[oa]s",
    "mil|milhar(?:es)?|[mb]ilh(?:ao|oes)|bili(?:ao|oes)|duzias?|dezenas?|centenas?|par de|virgula",
    "segundo|segundas?|terceir[oa]s?|quart[oa]s?|quint[oa]s?|sext[oa]s?|setim[oa]s?|oitav[oa]s?|non[oa]s?|decim[oa]|\\p{L}+gesim[oa]s?|centesim[oa]|milesim[oa]",
    "metades?|dobro|dobrou|duplicou|triplo|triplicou|quadruplo|tercos?",
    "mei[oa] (?:segundo|minuto|volta|hora|quilo|litro|grau|metro|duzia|por cento)",
    "uma? (?:minuto|hora|quilo|litro|grau|metro|quilometro|por cento)",
    // "É" sem acento é "e": "a curva um é…" e "a curva um e…" caem as duas.
    "(?:voltas?|curvas?|set?or(?:es)?|mudanca|marcha|posicao|lugar|nivel|modo|mapa|numero) um(?= ?(?:$|[^\\p{L} ]|(?:e|ou|foi|era|esta|ficou|(?:perd|ganh|trav|frei)\\p{L}*)(?!\\p{L})))",
  ]),
  // "Segundo os dados" é uma preposição; "foste o segundo a passar", não.
  usos: /(?<!\p{L})cada segundo(?!\p{L})|(?<!(?<!\p{L})(?:o|no|do|ao|pelo|em|um|meu|teu|seu|este|esse|aquele) |\p{L})segundo(?= (?:[oa]s?|consta)(?!\p{L}))/gu,
};

const ES: Numeros = {
  palavras: inteiras([
    "cero|dos|tres|cuatro|cinco|seis|siete|ocho|nueve|diez|once|doce|trece|catorce|quince|dieci(?:seis|siete|ocho|nueve)|veint(?:e|i\\p{L}+)",
    "treinta|cuarenta|cincuenta|sesenta|setenta|ochenta|noventa|cien|ciento|(?:dosc|tresc|cuatroc|quin|seisc|setec|ochoc|novec)ient[oa]s",
    "mil|miles|mill(?:on|ones)|docenas?|decenas?|centenas?|centenar(?:es)?|par de|un[oa] coma",
    "segund[oa]|segundas|tercer|tercer[oa]s?|cuart[oa]s?|quint[oa]s?|sext[oa]s?|septim[oa]s?|octav[oa]s?|noven[oa]s?|decim[oa]|\\p{L}+(?:decim|gesim)[oa]s?|centesim[oa]|milesim[oa]",
    "mitad(?:es)?|doble|triple|cuadruple|duplico|triplico|tercios?",
    "medi[oa] (?:segundo|minuto|vuelta|hora|kilo|litro|grado|metro|docena|por ciento)",
    "un[oa]? (?:minuto|hora|kilo|litro|grado|metro|kilometro|por ciento)",
    "(?:vueltas?|curvas?|sector(?:es)?|marcha|posicion|puesto|nivel|modo|mapa|numero) uno",
  ]),
  usos: /(?<!\p{L})cada segundo(?!\p{L})/gu,
};

const EN: Numeros = {
  palavras: inteiras([
    "zero|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|(?:thir|four|fif|six|seven|eigh|nine)teen|(?:twen|thir|for|fif|six|seven|eigh|nine)ty",
    "tens|hundreds?|thousands?|millions?|billions?|dozens?|couple|pair of|one point (?:one|oh)",
    "second|thirds?|fourths?|fifths?|sixths?|sevenths?|eighths?|ninths?|tenth|elevenths?|twelfths?|\\p{L}+t(?:een|ie)ths?|hundredth|thousandth",
    "half|halves|halved|quarters?|twice|thrice|doubled?|tripled?|quadrupled?",
    "(?:an?|one) (?:minute|hour|kilo|litre|degree|metre|kilometre|per ?cent)",
    "(?:laps?|turns?|corners?|sectors?|gear|position|level|mode|map|number) one",
  ]),
  usos: /(?<!\p{L})(?:(?:every|each|split) second|double[- ]check)(?!\p{L})/gu,
};

const NUMEROS: Record<Lingua, Numeros> = { "pt-PT": PT, "pt-BR": PT, "es-ES": ES, "en-GB": EN };

/** O texto diz algum número: algarismos (de qualquer escrita), numeração romana ou por palavras. */
export function temNumero(texto: string, lingua: Lingua): boolean {
  if (/\p{N}|(?<!\p{L})[IVX]{2,}(?!\p{L})/u.test(texto)) return true;
  const t = texto.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase().replace(/\s+/g, " ").trim();
  const { palavras, usos } = NUMEROS[lingua];
  return palavras.test(t.replace(usos, " "));
}
