// O texto como se diz: números, sinais e unidades por palavras (a voz da ElevenLabs baralha
// os algarismos: "+0,370 s" saía "cem", medido a 24/12/2026). O texto do ecrã não muda.
//
// - Diz-se o valor escrito, sem arredondar: "1:44,373" → "um minuto e quarenta e quatro vírgula
//   trezentos e setenta e três"; "+0,370 s" → "mais trezentas e setenta milésimas".
// - O que não se reconhece (códigos, números enormes, outras línguas) fica como está.
// - Sem rede nem estado; expressões regulares com repetições limitadas (tempo linear).

/** n = isolado ("um", "uno"); m = antes de nome masculino (ES "un"); f = feminino. */
type Genero = "n" | "m" | "f";
type Unidade = readonly [singular: string, plural: string, genero: Genero];

interface Lingua {
  inteiro(n: number, g: Genero): string;
  /** "3.ª" → "terceira"; null se não se disser assim. */
  ordinal(n: number, fem: boolean): string | null;
  /** Separador decimal da língua (o outro separa os milhares). */
  decimal: "," | ".";
  /** As decimais dizem-se algarismo a algarismo ("three zero six"). */
  algarismos: boolean;
  virgula: string;
  ponto: string;
  /** Entre os minutos e os segundos. */
  e: string;
  /** Entre os extremos de um intervalo ("10-15 metros"). */
  ate: string;
  /** "3/5" → "três de cinco" ("50/50" → "cinquenta, cinquenta"). */
  de: string;
  mais: string;
  menos: string;
  maisOuMenos: string;
  segundo: Unidade;
  minuto: Unidade;
  hora: Unidade;
  decima: Unidade;
  centesima: Unidade;
  milesima: Unidade;
  unidades: Record<string, Unidade>;
  /** Nomes femininos a seguir ao número ("duas voltas"). */
  feminino: RegExp;
  /** Nomes masculinos a seguir ao número (ES: "un", "veintiún"); com os femininos, dizem que
   *  "2.678 metros" são milhares. */
  masculino: RegExp;
  /** Antes do número, é um nome e não uma conta: "volta dois", "curva vinte e um". */
  etiqueta: RegExp;
  /** Artigo masculino que concordava com "segundos" e passa a concordar com "décimas". */
  artigos: Record<string, string>;
}

// ---- Números por palavras ---------------------------------------------------------------

/** Acima disto (6 algarismos) o número fica como está. */
const MAX_INTEIRO = 999_999;

const PT = "zero um dois três quatro cinco seis sete oito nove dez onze doze treze catorze quinze dezasseis dezassete dezoito dezanove".split(" ");
const BR: Record<number, string> = { 14: "quatorze", 16: "dezesseis", 17: "dezessete", 19: "dezenove" };
const PT_DEZENAS = "vinte trinta quarenta cinquenta sessenta setenta oitenta noventa".split(" ");
const PT_CENTENAS = "cento duzentos trezentos quatrocentos quinhentos seiscentos setecentos oitocentos novecentos".split(" ");
const PT_ORDINAIS = "primeiro segundo terceiro quarto quinto sexto sétimo oitavo nono".split(" ");
const PT_ORDINAIS_DEZ = "décimo vigésimo trigésimo quadragésimo quinquagésimo sexagésimo septuagésimo octogésimo nonagésimo".split(" ");

const inteiroPt = (br: boolean) => {
  const dizer = (n: number, g: Genero): string => {
    if (n >= 1000) {
      const k = Math.floor(n / 1000);
      const r = n % 1000;
      const mil = k === 1 ? "mil" : `${dizer(k, g)} mil`;
      return r === 0 ? mil : `${mil}${r < 100 || r % 100 === 0 ? " e " : " "}${dizer(r, g)}`;
    }
    if (n === 100) return "cem";
    if (n > 100) {
      const c = PT_CENTENAS[Math.floor(n / 100) - 1];
      const cento = g === "f" ? c.replace(/os$/, "as") : c;
      return n % 100 === 0 ? cento : `${cento} e ${dizer(n % 100, g)}`;
    }
    if (n >= 20) return PT_DEZENAS[Math.floor(n / 10) - 2] + (n % 10 === 0 ? "" : ` e ${dizer(n % 10, g)}`);
    if (g === "f" && n === 1) return "uma";
    if (g === "f" && n === 2) return "duas";
    return (br && BR[n]) || PT[n];
  };
  return dizer;
};

function ordinalPt(n: number, fem: boolean): string | null {
  if (n < 1 || n > 99) return null;
  const partes = [n >= 10 ? PT_ORDINAIS_DEZ[Math.floor(n / 10) - 1] : "", n % 10 ? PT_ORDINAIS[(n % 10) - 1] : ""];
  return partes.filter(Boolean).map((p) => (fem ? p.replace(/o$/, "a") : p)).join(" ");
}

const ES = ("cero uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciséis diecisiete dieciocho " +
  "diecinueve veinte veintiuno veintidós veintitrés veinticuatro veinticinco veintiséis veintisiete veintiocho veintinueve").split(" ");
const ES_DEZENAS = "treinta cuarenta cincuenta sesenta setenta ochenta noventa".split(" ");
const ES_CENTENAS = "ciento doscientos trescientos cuatrocientos quinientos seiscientos setecientos ochocientos novecientos".split(" ");
const ES_ORDINAIS = "primero segundo tercero cuarto quinto sexto séptimo octavo noveno décimo".split(" ");

function inteiroEs(n: number, g: Genero): string {
  if (n >= 1000) {
    const k = Math.floor(n / 1000);
    const mil = k === 1 ? "mil" : `${inteiroEs(k, g === "f" ? "f" : "m")} mil`;
    return n % 1000 === 0 ? mil : `${mil} ${inteiroEs(n % 1000, g)}`;
  }
  if (n === 100) return "cien";
  if (n > 100) {
    const c = ES_CENTENAS[Math.floor(n / 100) - 1];
    const cento = g === "f" ? c.replace(/os$/, "as") : c;
    return n % 100 === 0 ? cento : `${cento} ${inteiroEs(n % 100, g)}`;
  }
  if (n >= 30) return ES_DEZENAS[Math.floor(n / 10) - 3] + (n % 10 === 0 ? "" : ` y ${inteiroEs(n % 10, g)}`);
  if (n === 1) return g === "f" ? "una" : g === "m" ? "un" : "uno";
  if (n === 21) return g === "f" ? "veintiuna" : g === "m" ? "veintiún" : "veintiuno";
  return ES[n];
}

const EN = ("zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen " +
  "eighteen nineteen").split(" ");
const EN_DEZENAS = "twenty thirty forty fifty sixty seventy eighty ninety".split(" ");
const EN_ORDINAIS: Record<string, string> = {
  one: "first", two: "second", three: "third", five: "fifth", eight: "eighth", nine: "ninth", twelve: "twelfth",
};

function inteiroEn(n: number): string {
  if (n >= 1000) {
    const r = n % 1000;
    return `${inteiroEn(Math.floor(n / 1000))} thousand${r === 0 ? "" : `${r < 100 ? " and " : " "}${inteiroEn(r)}`}`;
  }
  if (n >= 100) return `${EN[Math.floor(n / 100)]} hundred${n % 100 === 0 ? "" : ` and ${inteiroEn(n % 100)}`}`;
  if (n >= 20) return EN_DEZENAS[Math.floor(n / 10) - 2] + (n % 10 === 0 ? "" : `-${EN[n % 10]}`);
  return EN[n];
}

// ---- As línguas -------------------------------------------------------------------------

const PORTUGUES: Lingua = {
  inteiro: inteiroPt(false),
  ordinal: ordinalPt,
  decimal: ",",
  algarismos: false,
  virgula: "vírgula",
  ponto: "ponto",
  e: " e ",
  ate: " a ",
  de: " de ",
  mais: "mais",
  menos: "menos",
  maisOuMenos: "mais ou menos",
  segundo: ["segundo", "segundos", "m"],
  minuto: ["minuto", "minutos", "m"],
  hora: ["hora", "horas", "f"],
  decima: ["décima", "décimas", "f"],
  centesima: ["centésima", "centésimas", "f"],
  milesima: ["milésima", "milésimas", "f"],
  unidades: {
    "km/h": ["quilómetro por hora", "quilómetros por hora", "m"],
    "m/s": ["metro por segundo", "metros por segundo", "m"],
    km: ["quilómetro", "quilómetros", "m"],
    m: ["metro", "metros", "m"],
    cm: ["centímetro", "centímetros", "m"],
    mm: ["milímetro", "milímetros", "m"],
    kg: ["quilo", "quilos", "m"],
    l: ["litro", "litros", "m"],
    "°": ["grau", "graus", "m"],
    "%": ["por cento", "por cento", "n"],
    x: ["vez", "vezes", "f"],
  },
  feminino:
    /^(?:voltas?|curvas?|d[ée]cimas?|cent[ée]simas?|mil[ée]simas?|vez(?:es)?|horas?|corridas?|paradas?|sa[íi]das?|freadas?|pessoas?|pistas?|tentativas?|semanas?|rodas?|mudanças?|marchas?|coisas?|retas?|v[áa]lidas?|inv[áa]lidas?|últimas?|primeiras?|boas?|novas?|rpm|das|contam?|placas?|referências?|equipas?|equipes?|bandeiras?|zonas?|vitórias?|medidas?|\p{L}{2,20}(?:ção|ções|são|sões|gem|gens|dades?))$/iu,
  masculino: /^(?:metros?|quil[óôo]metros?|quilos?|litros?|graus?|pontos?|caracteres|euros?)$/iu,
  etiqueta: /(?<!\p{L})(?:voltas?|curvas?|setor(?:es)?|lugar|posição|mudança|marcha|placas?|mapa|modo|nível|número|plano)\s$/iu,
  artigos: { os: "as", dos: "das", nos: "nas", aos: "às", uns: "umas", esses: "essas", estes: "estas", pelos: "pelas" },
};

const LINGUAS: Record<string, Lingua> = {
  "pt-PT": PORTUGUES,
  "pt-BR": {
    ...PORTUGUES,
    inteiro: inteiroPt(true),
    decima: ["décimo", "décimos", "m"],
    centesima: ["centésimo", "centésimos", "m"],
    milesima: ["milésimo", "milésimos", "m"],
    unidades: {
      ...PORTUGUES.unidades,
      "km/h": ["quilômetro por hora", "quilômetros por hora", "m"],
      km: ["quilômetro", "quilômetros", "m"],
    },
    artigos: {},
  },
  "es-ES": {
    inteiro: inteiroEs,
    // Acima de 10 diz-se o número ("la quince").
    ordinal: (n, fem) => (n < 1 || n > 10 ? null : fem ? ES_ORDINAIS[n - 1].replace(/o$/, "a") : ES_ORDINAIS[n - 1]),
    decimal: ",",
    algarismos: false,
    virgula: "coma",
    ponto: "punto",
    e: " y ",
    ate: " a ",
    de: " de ",
    mais: "más",
    menos: "menos",
    maisOuMenos: "más o menos",
    segundo: ["segundo", "segundos", "m"],
    minuto: ["minuto", "minutos", "m"],
    hora: ["hora", "horas", "f"],
    decima: ["décima", "décimas", "f"],
    centesima: ["centésima", "centésimas", "f"],
    milesima: ["milésima", "milésimas", "f"],
    unidades: {
      "km/h": ["kilómetro por hora", "kilómetros por hora", "m"],
      "m/s": ["metro por segundo", "metros por segundo", "m"],
      km: ["kilómetro", "kilómetros", "m"],
      m: ["metro", "metros", "m"],
      cm: ["centímetro", "centímetros", "m"],
      mm: ["milímetro", "milímetros", "m"],
      kg: ["kilo", "kilos", "m"],
      l: ["litro", "litros", "m"],
      "°": ["grado", "grados", "m"],
      "%": ["por ciento", "por ciento", "n"],
      x: ["vez", "veces", "f"],
    },
    feminino:
      /^(?:vueltas?|curvas?|d[ée]cimas?|cent[ée]simas?|mil[ée]simas?|vez|veces|horas?|carreras?|paradas?|salidas?|frenadas?|personas?|pistas?|semanas?|ruedas?|marchas?|cosas?|rectas?|v[áa]lidas?|inv[áa]lidas?|últimas?|primeras?|buenas?|nuevas?|rpm|las|cuentan?|placas?|referencias?|banderas?|zonas?|victorias?|\p{L}{2,20}(?:ci[óo]n|ciones|si[óo]n|siones|dad|dades))$/iu,
    masculino:
      /^(?:segundos?|minutos?|metros?|kil[óo]metros?|kilos?|litros?|grados?|puntos?|coches?|sector(?:es)?|avisos?|intentos?|puestos?|neum[áa]ticos?|juegos?|d[íi]as?|clics?|stints?|pilotos?|rival(?:es)?|bar(?:es)?|psi)$/iu,
    etiqueta: /(?<!\p{L})(?:vueltas?|curvas?|sector(?:es)?|puesto|posición|marcha|placas?|mapa|modo|nivel|número|plan)\s$/iu,
    artigos: { los: "las", unos: "unas", esos: "esas", estos: "estas" },
  },
  "en-GB": {
    inteiro: inteiroEn,
    ordinal: (n) => inteiroEn(n).replace(/[a-z]+$/, (p) => EN_ORDINAIS[p] ?? (p.endsWith("y") ? `${p.slice(0, -1)}ieth` : `${p}th`)),
    decimal: ".",
    algarismos: true,
    virgula: "point",
    ponto: "point",
    e: " ",
    ate: " to ",
    de: " of ",
    mais: "plus",
    menos: "minus",
    maisOuMenos: "plus or minus",
    segundo: ["second", "seconds", "n"],
    minuto: ["minute", "minutes", "n"],
    hora: ["hour", "hours", "n"],
    decima: ["tenth", "tenths", "n"],
    centesima: ["hundredth", "hundredths", "n"],
    milesima: ["thousandth", "thousandths", "n"],
    unidades: {
      "km/h": ["kilometre an hour", "kilometres an hour", "n"],
      "m/s": ["metre per second", "metres per second", "n"],
      km: ["kilometre", "kilometres", "n"],
      m: ["metre", "metres", "n"],
      cm: ["centimetre", "centimetres", "n"],
      mm: ["millimetre", "millimetres", "n"],
      kg: ["kilo", "kilos", "n"],
      l: ["litre", "litres", "n"],
      "°": ["degree", "degrees", "n"],
      "%": ["per cent", "per cent", "n"],
      x: ["time", "times", "n"],
    },
    feminino: /^$/,
    masculino: /^$/,
    etiqueta: /^$/,
    artigos: {},
  },
};

/** A língua, ou a que tem a mesma base ("es-MX" → es-ES); null: o texto fica como está. */
function linguaDe(codigo: string): Lingua | null {
  if (Object.hasOwn(LINGUAS, codigo)) return LINGUAS[codigo];
  const base = codigo.slice(0, 2);
  return base === "pt" ? PORTUGUES : base === "es" ? LINGUAS["es-ES"] : base === "en" ? LINGUAS["en-GB"] : null;
}

// ---- Peças ------------------------------------------------------------------------------

/** Um número escrito: inteiro, com decimais, ou várias partes ("0.2.2"). */
type Numero = { int: string; dec?: string; literal?: boolean } | { partes: string[]; sep: "." | "," };

const zeros = (s: string) => /^0*$/.test(s);
const comUnidade = (n: number, u: Unidade) => (n === 1 ? u[0] : u[1]);

/** Algarismos com zeros à esquerda, ou decimais: "045" → "zero quarenta e cinco". */
function algarismos(d: string, l: Lingua): string {
  if (l.algarismos || d.length > 3) return [...d].map((c) => l.inteiro(Number(c), "n")).join(" ");
  const resto = d.replace(/^0+/, "");
  const z = Array(d.length - resto.length).fill(l.inteiro(0, "n"));
  return [...z, ...(resto ? [l.inteiro(Number(resto), "n")] : [])].join(" ");
}

/** O número escrito `cru`; null se não se perceber ou for grande demais. `tempo`: é uma duração
 *  (o ponto ou a vírgula são sempre decimais); `comNome`: tem unidade ou nome a seguir. */
function lerNumero(cru: string, l: Lingua, tempo: boolean, comNome: boolean): Numero | null {
  const g = cru.split(/[.,]/);
  const s = cru.replace(/\d/g, "");
  const milhares = (p: string[]) => p[0].length <= 3 && !p[0].startsWith("0") && p.slice(1).every((x) => x.length === 3);
  const inteiroOk = (i: string) => (Number(i) <= MAX_INTEIRO ? i : null);
  let n: { int: string | null; dec?: string; literal?: boolean };
  if (s === "") n = { int: inteiroOk(cru) };
  else if (s.length === 1) {
    if (s !== l.decimal && !tempo && milhares(g)) {
      // "2.678 m" são milhares. Sozinho ("58.204") tanto pode ser um tempo escrito com ponto:
      // diz-se o ponto, sem escolher.
      n = comNome || s === "," ? { int: inteiroOk(g.join("")) } : { int: inteiroOk(g[0]), dec: g[1], literal: true };
    } else n = { int: inteiroOk(g[0]), dec: g[1] };
  } else if (milhares(g) && new Set(s).size === 1) n = { int: inteiroOk(g.join("")) };
  else if (milhares(g.slice(0, -1)) && s.at(-1) === l.decimal && !s.slice(0, -1).includes(l.decimal)) {
    n = { int: inteiroOk(g.slice(0, -1).join("")), dec: g.at(-1) };
  } else if (new Set(s).size === 1 && g.every((x) => x.length <= 6)) return { partes: g, sep: s[0] as "." | "," };
  else return null;
  return n.int === null ? null : { int: n.int, dec: n.dec, literal: n.literal };
}

const inteiroTexto = (s: string, l: Lingua, g: Genero) =>
  s.length > 1 && s.startsWith("0") ? algarismos(s, l) : l.inteiro(Number(s), g);

function dizerNumero(n: Numero, l: Lingua, g: Genero): string {
  if ("partes" in n) return n.partes.map((p) => inteiroTexto(p, l, "n")).join(n.sep === "." ? ` ${l.ponto} ` : ", ");
  if (n.dec === undefined) return inteiroTexto(n.int, l, g);
  return `${inteiroTexto(n.int, l, "n")} ${n.literal ? l.ponto : l.virgula} ${algarismos(n.dec, l)}`;
}

/** Uma duração em segundos. Abaixo de 1 s, em décimas, centésimas ou milésimas (as que lá
 *  estão escritas: "0,370" são 370 milésimas); a partir daí, "um vírgula dois segundos". */
function dizerSegundos(int: string, dec: string | undefined, l: Lingua): { texto: string; genero: Genero; n: number } {
  const i = Number(int);
  if (dec === undefined || zeros(dec)) return { texto: `${l.inteiro(i, l.segundo[2])} ${comUnidade(i, l.segundo)}`, genero: l.segundo[2], n: i };
  if (i > 0 || dec.length > 3) {
    return { texto: `${l.inteiro(i, "n")} ${l.virgula} ${algarismos(dec, l)} ${l.segundo[1]}`, genero: l.segundo[2], n: 2 };
  }
  const d = zeros(dec.slice(1)) ? dec[0] : dec;
  const u = [l.decima, l.centesima, l.milesima][d.length - 1];
  const n = Number(d);
  return { texto: `${l.inteiro(n, u[2])} ${comUnidade(n, u)}`, genero: u[2], n };
}

// ---- Expressões -------------------------------------------------------------------------

const NUM = String.raw`\d{1,12}(?:[.,]\d{1,12}){0,4}(?!\d)`;
/** Não a meio de uma palavra, de um código ("B1.6.3a") nem de outro número. */
const INICIO = String.raw`(?<![\p{L}\p{N}_]|\p{N}[.,])`;
const FIM = String.raw`(?![\p{L}\p{N}_])`;
/** Sinal colado ao número ("-0,3"); com espaço, só + ± − (o "- " é um travessão), ou "- 0,3"
 *  no princípio, depois de dois pontos ou de um parêntese. */
const SINAL = String.raw`(?<![\p{L}_])[+±−]\s?|(?<![\p{L}\p{N}_])[-–](?=\d)|(?<=(?:^|[:(])\s?)[-–]\s(?=\d{1,3}[.,]\d)`;
const SEGUNDOS = "segundos?|seconds?|segs?|secs?|s";
const RE_SEGUNDOS = new RegExp(`^(?:${SEGUNDOS})$`);
const UNIDADES = String.raw`km\/h|kmh|kph|m\/s|km|cm|mm|ms|min|kg|m|h|[lL]|x|[°º]\s?C|°|%|${SEGUNDOS}`;

const RE_BARRA = /(?<![\p{L}\p{N}.,/:])(\d{1,4})\/(\d{1,4})(?:\/(\d{1,4}))?(?![\p{L}\p{N}/]|[.,]\d)/gu;
const RE_SIGLAS_SEGUIDAS = /(?<=\p{L}\p{N}{1,3})[-–/](?=\p{L}{1,3}\p{N})/gu;
const RE_HORAS = new RegExp(`${INICIO}(\\d{1,2}):([0-5]\\d):([0-5]\\d)(?:[.,](\\d{1,3}))?(?!\\p{N}|[:.,]\\p{N})`, "gu");
const RE_VOLTA = new RegExp(`(${SINAL})?${INICIO}(\\d{1,3}):([0-5]\\d)(?:[.,](\\d{1,3}))?(?!\\p{N}|[:.,]\\p{N})(?:\\s?(${SEGUNDOS})${FIM})?`, "gu");
const RE_MIN_SEG = new RegExp(`(${SINAL})?${INICIO}(\\d{1,2})(?:m|'|\\s?min)\\s?([0-5]\\d)(?:[.,](\\d{1,3}))?\\s?(?:${SEGUNDOS})${FIM}`, "gu");
const RE_ORDINAL = /(?<![\p{L}\p{N}_]|\p{N}[.,])(\d{1,3})(?:(\.?)([ªº])(?!\s?C(?!\p{L}))|(\.?er|st|nd|rd|th)(?![\p{L}\p{N}]))/gu;
const RE_NUMERO = new RegExp(
  `(?:(?<!\\p{L})(\\p{L}{2,12})\\s)?(${SINAL})?${INICIO}(${NUM})((?:[-–]${NUM}){0,11})(?:\\s?(${UNIDADES})${FIM})?(?![\\p{L}\\p{N}_]|[-–]\\d)`,
  "gu",
);
const RE_SIGLA = new RegExp(`${INICIO}(\\p{L}{1,10})(\\d{1,4})(\\p{L}?)(?![\\p{L}\\p{N}_]|[.,]\\d)`, "gu");
const RE_NUMERO_LETRA = new RegExp(`${INICIO}(\\d{1,4})(\\p{L}{1,2})(?![\\p{L}\\p{N}_]|[.,]\\d)`, "gu");

const LIGACAO = "(?:e|a|o|u|y|ou|de|and|or|to|of)";
/** O número sem unidade é o primeiro de uma lista que acaba em segundos ("entre 0,2 e 0,3 s"). */
const RE_LISTA_SEGUNDOS = new RegExp(`^(?:(?:,|\\s${LIGACAO})\\s[+\\-−–]?\\d{1,3}[.,]\\d{1,3}){1,6}\\s?(?:${SEGUNDOS})${FIM}`, "u");
const RE_NOME = new RegExp(`^(?:[-–/\\s]${LIGACAO}\\s\\d{1,4})?\\s(\\p{L}{1,30})(?:\\s(\\p{L}{1,30}))?`, "iu");
const RE_LISTA_ANTES = new RegExp(`\\s\\d{1,4}(?:(?:,|\\s${LIGACAO})\\s\\d{1,4}){0,8}(?:,|\\s${LIGACAO})\\s$`, "iu");
/** Entre o número e o nome, não dizem o género ("as 2 melhores voltas", "2 de las 12"). */
const NEUTROS = /^(?:de|melhores|piores|seguintes|restantes|mejores|peores|siguientes)$/iu;

/** O género de um número sem unidade, pelo nome que se segue; uma etiqueta antes ("volta 2",
 *  "voltas 1, 2") ganha. */
function generoDe(antes: string, depois: string, l: Lingua): Genero {
  const a = antes.slice(-80);
  if (l.etiqueta.test(a) || l.etiqueta.test(a.replace(RE_LISTA_ANTES, " "))) return "n";
  const m = RE_NOME.exec(depois.slice(0, 80));
  for (const p of m ? [m[1], m[2]] : []) {
    if (!p) break;
    if (l.feminino.test(p)) return "f";
    if (l.masculino.test(p)) return "m";
    if (!NEUTROS.test(p)) break;
  }
  return "n";
}

function unidadeDe(un: string, l: Lingua): Unidade {
  if (RE_SEGUNDOS.test(un)) return l.segundo;
  if (/^[°º]/.test(un)) return l.unidades["°"];
  const outras: Record<string, Unidade> = { min: l.minuto, h: l.hora, ms: l.milesima, L: l.unidades.l, kmh: l.unidades["km/h"], kph: l.unidades["km/h"] };
  return outras[un] ?? l.unidades[un];
}

function sinalDe(s: string | undefined, l: Lingua): string {
  const c = s?.trim();
  return !c ? "" : `${c === "+" ? l.mais : c === "±" ? l.maisOuMenos : l.menos} `;
}

/** "1:35,306": minutos, segundos e milésimas. Sem decimais ("1:45") pode ser um tempo ou uma
 *  hora do dia: "um quarenta e cinco" serve para os dois. */
function dizerVolta(min: string, seg: string, dec: string | undefined, l: Lingua): string {
  const m = Number(min);
  if (m === 0) return dizerSegundos(seg, dec, l).texto;
  if (dec === undefined) return `${l.inteiro(m, "n")} ${seg === "00" ? algarismos(seg, l) : inteiroTexto(seg, l, "n")}`;
  const minutos = `${l.inteiro(m, l.minuto[2])} ${comUnidade(m, l.minuto)}`;
  if (zeros(dec)) return Number(seg) === 0 ? minutos : `${minutos}${l.e}${dizerSegundos(seg, undefined, l).texto}`;
  return `${minutos}${l.e}${l.inteiro(Number(seg), "n")} ${l.virgula} ${algarismos(dec, l)}`;
}

/** Anos em inglês: "twenty twenty-six". */
function ano(n: number): string | null {
  if (n < 1900 || n > 2099 || (n >= 2000 && n < 2010) || n === 1900) return null;
  const r = n % 100;
  return `${inteiroEn(Math.floor(n / 100))} ${r < 10 ? `oh ${EN[r]}` : inteiroEn(r)}`;
}
const RE_CONTAGEM_EN = /^\s(?:metres?|meters?|laps?|points?|rpm|revs|times|kilometres?|characters)(?!\p{L})/iu;

interface Quantidade {
  /** A palavra antes do número (o artigo concorda com o que se diz). */
  palavra?: string;
  sinal?: string;
  /** Um número, ou os de um intervalo ou de uma sequência ("10-15", "1-2-3"). */
  numeros: string[];
  un?: string;
  /** O texto à volta, para o género e para as listas. */
  antes: string;
  depois: string;
}

/** Números com sinal e unidade: "+0,370 s", "10-15 metros", "2 voltas". null: não se percebe. */
function dizerQuantidade(q: Quantidade, l: Lingua): string | null {
  const s = q.un === undefined ? /^0[.,]\d{1,3}$/.test(q.numeros[0]) && RE_LISTA_SEGUNDOS.test(q.depois) : RE_SEGUNDOS.test(q.un);
  const nome = /^\s(\p{L}+)/u.exec(q.depois.slice(0, 40))?.[1] ?? "";
  const nomeado = q.un !== undefined || l.feminino.test(nome) || l.masculino.test(nome);
  const nums: Numero[] = [];
  for (const cru of q.numeros) {
    const n = lerNumero(cru, l, s || q.un === "min", nomeado);
    if (n === null) return null;
    nums.push(n);
  }
  const valor = (x: Numero) => ("partes" in x ? NaN : Number(`${x.int}.${x.dec ?? 0}`));
  const juntar = (ditos: string[]) => ditos.join(nums.length === 2 && valor(nums[0]) < valor(nums[1]) ? l.ate : ", ");
  // Diferença nula: sem sinal ("mais zero" não quer dizer nada).
  const sinal = nums.length === 1 && valor(nums[0]) === 0 ? "" : sinalDe(q.sinal, l);
  const inicio = (palavra = q.palavra) => `${palavra ? `${palavra} ` : ""}${sinal && /\d$/.test(q.antes) ? " " : ""}${sinal}`;

  // Segundos, e milissegundos certos (são os mesmos segundos com três decimais).
  const segs = nums.map((x) => {
    if ("partes" in x) return null;
    if (q.un === "ms" && x.dec === undefined) return { int: String(Math.floor(Number(x.int) / 1000)), dec: x.int.padStart(3, "0").slice(-3) };
    return s ? x : null;
  });
  if (segs.every((x) => x !== null)) {
    const ditos = segs.map((x) => dizerSegundos(x.int, x.dec, l));
    let palavra = q.palavra;
    // "os 0,3 segundos" → "as três décimas"; sem troca que sirva (uma só décima, ou "nos
    // primeiros 0,3 s"), ficam os segundos: "uns zero vírgula um segundos".
    if (palavra && ditos[0].genero === "f" && /(?:os|uns)$/i.test(palavra) && palavra.toLowerCase() !== l.menos) {
      const novo = ditos[0].n === 1 ? undefined : l.artigos[palavra.toLowerCase()];
      if (!novo) return `${inicio()}${juntar(segs.map((x) => dizerNumero(x, l, "n")))} ${l.segundo[1]}`;
      palavra = /^\p{Lu}/u.test(palavra) ? novo[0].toUpperCase() + novo.slice(1) : novo;
    }
    return `${inicio(palavra)}${juntar(ditos.map((x) => x.texto))}`;
  }

  const u = q.un === undefined ? undefined : unidadeDe(q.un, l);
  const g = u ? u[2] : generoDe(q.antes, q.depois, l);
  const ditos = nums.map((x) => {
    const n = u || "partes" in x || x.dec !== undefined || x.int.length !== 4 ? null : Number(x.int);
    return (n !== null && l === LINGUAS["en-GB"] && !RE_CONTAGEM_EN.test(q.depois) && ano(n)) || dizerNumero(x, l, g);
  });
  const ultimo = nums[nums.length - 1];
  const unidade = !u ? "" : ` ${"partes" in ultimo || ultimo.dec !== undefined ? u[1] : comUnidade(Number(ultimo.int), u)}`;
  return `${inicio()}${juntar(ditos)}${unidade}`;
}

// ---- Texto ------------------------------------------------------------------------------

function converter(texto: string, l: Lingua): string {
  return texto
    .replace(/(^|[\s(+\-−–±])([.,]\d)/g, (_, a: string, b: string) => `${a}0${b}`)
    .replace(/(\d)\s?[x×]\s?(?=\d)/g, "$1 x ")
    // Dois números seguidos colavam-se: "T9 0,042 s" ouvia-se "T novecentos e quarenta e dois".
    .replace(/(\d[A-Z]?)\s(?=\d)/g, "$1, ")
    .replace(RE_BARRA, (_, a: string, b: string, c?: string) =>
      c === undefined && Number(a) >= Number(b) ? `${a}, ${b}` : [a, b, c].filter(Boolean).join(l.de))
    .replace(RE_SIGLAS_SEGUIDAS, ", ")
    .replace(RE_HORAS, (_, h: string, m: string, s: string, dec?: string) =>
      `${l.inteiro(Number(h), l.hora[2])} ${comUnidade(Number(h), l.hora)}, ` +
      `${l.inteiro(Number(m), l.minuto[2])} ${comUnidade(Number(m), l.minuto)}${l.e}${
        dec && !zeros(dec) ? `${l.inteiro(Number(s), "n")} ${l.virgula} ${algarismos(dec, l)}` : dizerSegundos(s, undefined, l).texto
      }`)
    .replace(RE_VOLTA, (_, sinal: string | undefined, m: string, s: string, dec?: string, un?: string) => {
      const v = dizerVolta(m, s, dec, l);
      return `${sinalDe(sinal, l)}${v}${un && !v.endsWith(l.segundo[1]) && Number(m) > 0 ? ` ${l.segundo[1]}` : ""}`;
    })
    .replace(RE_MIN_SEG, (_, sinal: string | undefined, m: string, s: string, dec?: string) =>
      `${sinalDe(sinal, l)}${dizerVolta(m, s, dec ?? "0", l)}`)
    .replace(RE_ORDINAL, (cru: string, d: string, ponto: string | undefined, genero: string | undefined, sufixo: string | undefined) => {
      const n = Number(d);
      if (genero) {
        // "45º" sem ponto são graus mal escritos, não o quadragésimo quinto.
        if (genero === "º" && !ponto && n > 30) return `${l.inteiro(n, "m")} ${l.unidades["°"][1]}`;
        return l.ordinal(n, genero === "ª") ?? l.inteiro(n, "n");
      }
      if (sufixo?.endsWith("er")) return l === LINGUAS["es-ES"] && (n === 1 || n === 3) ? (n === 1 ? "primer" : "tercer") : cru;
      return l === LINGUAS["en-GB"] ? l.ordinal(n, false) ?? cru : cru;
    })
    .replace(RE_NUMERO, (cru: string, palavra: string | undefined, sinal: string | undefined, num: string, mais: string, un: string | undefined, ...resto) => {
      const todo = resto.at(-1) as string;
      const i = resto.at(-2) as number;
      return dizerQuantidade({
        palavra,
        sinal,
        numeros: [num, ...(mais ? mais.slice(1).split(/[-–]/) : [])],
        un,
        antes: todo.slice(0, i + (palavra ? palavra.length + 1 : 0)),
        depois: todo.slice(i + cru.length),
      }, l) ?? cru;
    })
    .replace(RE_SIGLA, (_, a: string, n: string, b: string) => `${a} ${inteiroTexto(n, l, "n")}${b ? ` ${b.toUpperCase()}` : ""}`)
    .replace(RE_NUMERO_LETRA, (_, n: string, a: string) => `${inteiroTexto(n, l, "n")} ${a.toUpperCase()}`);
}

/** O texto para a voz da `lingua` (código com país). Nunca passa de `max` caracteres: se por
 *  palavras não couber, as últimas partes ficam com os algarismos (nunca se corta nada). */
export function textoFalado(texto: string, lingua: string, max = Infinity): string {
  const l = linguaDe(lingua);
  if (!l) return texto;
  const tudo = converter(texto, l);
  if (tudo.length <= max) return tudo;
  let falta = texto.length;
  let dito = "";
  for (const parte of texto.split(/(?<=[.!?…;,:]\s)/)) {
    falta -= parte.length;
    const p = converter(parte, l);
    dito += dito.length + p.length + falta <= max ? p : parte;
  }
  return dito;
}
