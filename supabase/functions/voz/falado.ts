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
  /** Em minúsculas (é assim que se procuram). */
  unidades: Record<string, Unidade>;
  /** "1/2" etc.; antes de um nome feminino, `meia`; antes de "de", `metade`. */
  fracoes: Record<string, string>;
  meia: string;
  metade: string;
  /** Nomes femininos a seguir ao número ("duas voltas"). */
  feminino: RegExp;
  /** Outras palavras no feminino: dizem o género ("duas inválidas"), menos numa lista com
   *  etiqueta ("curvas um e dois seguidas"). */
  concorda: RegExp;
  /** Nomes masculinos a seguir ao número (ES: "un", "veintiún"); com os femininos, dizem que
   *  "2.678 metros" são milhares. */
  masculino: RegExp;
  /** Antes do número, é um nome e não uma conta: "volta dois", "curva vinte e um". */
  etiqueta: RegExp;
  /** ES: palavras que não são o que se conta ("uno es…"); antes de qualquer outra, "un". */
  isolado?: RegExp;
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
    mph: ["milha por hora", "milhas por hora", "f"],
    rpm: ["rpm", "rpm", "f"],
    psi: ["psi", "psi", "m"],
    bar: ["bar", "bar", "m"],
    kpa: ["quilopascal", "quilopascais", "m"],
    nm: ["newton-metro", "newton-metros", "m"],
    mj: ["megajoule", "megajoules", "m"],
    g: ["G", "G", "m"],
  },
  fracoes: { "1/2": "meio", "1/3": "um terço", "2/3": "dois terços", "1/4": "um quarto", "3/4": "três quartos" },
  meia: "meia",
  metade: "metade",
  feminino:
    /^(?:voltas?|curvas?|d[ée]cimas?|cent[ée]simas?|mil[ée]simas?|vez(?:es)?|horas?|corridas?|paradas?|sa[íi]das?|freadas?|pessoas?|pistas?|tentativas?|semanas?|rodas?|mudanças?|marchas?|coisas?|retas?|rpm|placas?|referências?|equipas?|equipes?|bandeiras?|zonas?|vitórias?|medidas?|s[ée]ries?|chicanes?|tarefas?|asas?|linhas?|trajet[óo]rias?|falhas?|zebras?|chances?|largadas?|rondas?|etapas?|partes?|provas?|perguntas?|dicas?|diferenças?|\p{L}{2,20}(?:ção|ções|são|sões|gem|gens|dades?))$/iu,
  concorda:
    /^(?:v[áa]lidas?|inv[áa]lidas?|últimas?|primeiras?|boas?|novas?|outras?|[úu]nicas?|limpas?|r[áa]pidas?|lentas?|das|contam?|\p{L}{3,20}(?:adas?|idas?))$/iu,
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
      mph: ["milla por hora", "millas por hora", "f"],
      rpm: ["rpm", "rpm", "f"],
      psi: ["psi", "psi", "m"],
      bar: ["bar", "bar", "m"],
      kpa: ["kilopascal", "kilopascales", "m"],
      nm: ["newton metro", "newton metros", "m"],
      mj: ["megajulio", "megajulios", "m"],
      g: ["G", "G", "m"],
    },
    fracoes: { "1/2": "medio", "1/3": "un tercio", "2/3": "dos tercios", "1/4": "un cuarto", "3/4": "tres cuartos" },
    meia: "media",
    metade: "la mitad",
    feminino:
      /^(?:vueltas?|curvas?|d[ée]cimas?|cent[ée]simas?|mil[ée]simas?|vez|veces|horas?|carreras?|paradas?|salidas?|frenadas?|personas?|pistas?|semanas?|ruedas?|marchas?|cosas?|rectas?|rpm|placas?|referencias?|banderas?|zonas?|victorias?|series?|tandas?|tareas?|trazadas?|l[íi]neas?|trayectorias?|pruebas?|chicanes?|rondas?|etapas?|partes?|preguntas?|diferencias?|\p{L}{2,20}(?:ci[óo]n|ciones|si[óo]n|siones|dad|dades))$/iu,
    concorda:
      /^(?:v[áa]lidas?|inv[áa]lidas?|últimas?|primeras?|buenas?|nuevas?|otras?|solas?|[úu]nicas?|limpias?|r[áa]pidas?|lentas?|las|cuentan?|\p{L}{3,20}(?:adas?|idas?))$/iu,
    masculino:
      /^(?:segundos?|minutos?|metros?|kil[óo]metros?|kilos?|litros?|grados?|puntos?|coches?|sector(?:es)?|avisos?|intentos?|puestos?|neum[áa]ticos?|juegos?|d[íi]as?|clics?|stints?|pilotos?|rival(?:es)?|bar(?:es)?|psi)$/iu,
    etiqueta: /(?<!\p{L})(?:vueltas?|curvas?|sector(?:es)?|puesto|posición|marcha|placas?|mapa|modo|nivel|número|plan)\s$/iu,
    isolado:
      /^(?:al?|del?|y|e|o|u|en|con|sin|por|para|entre|hasta|desde|sobre|seg[úu]n|que|si|se|no|ni|ya|m[áa]s|menos|cada|como|pero|porque|cuando|mientras|donde|antes|despu[ée]s|luego|hoy|ahora|sólo|tambi[ée]n|muy|la|las|el|los|lo|te|me|le|tu|su|es|son|era|eran|fue|fueron|est[áa]|est[áa]n|ha|han|hay|tiene|queda|quedan|vale|valen|sale|llega|sigue|\p{L}{1,20}ó)$/iu,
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
      mph: ["mile an hour", "miles an hour", "n"],
      rpm: ["rpm", "rpm", "n"],
      psi: ["psi", "psi", "n"],
      bar: ["bar", "bar", "n"],
      kpa: ["kilopascal", "kilopascals", "n"],
      nm: ["newton metre", "newton metres", "n"],
      mj: ["megajoule", "megajoules", "n"],
      g: ["G", "G", "n"],
    },
    fracoes: { "1/2": "half", "1/3": "one third", "2/3": "two thirds", "1/4": "one quarter", "3/4": "three quarters" },
    meia: "half",
    metade: "half",
    feminino: /^$/,
    concorda: /^$/,
    masculino: /^$/,
    etiqueta: /(?<!\p{L})(?:laps?|turns?|corners?|sectors?|gear|position|map|mode|level|number)\s$/iu,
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

const NUM = String.raw`\d{1,12}(?:[.,]\d{1,12}){0,11}(?!\d)`;
/** Não a meio de uma palavra, de um código ("B1.6.3a") nem de outro número. */
const INICIO = String.raw`(?<![\p{L}\p{N}_]|\p{N}[.,])`;
const FIM = String.raw`(?![\p{L}\p{N}_])`;
/** Sinal colado ao número ("-0,3"); com espaço, só + ± − (o "- " é um travessão), ou "- 0,3"
 *  depois de um parêntese ou de uma curva ou setor ("T6: - 0,271 s"). */
const SINAL = String.raw`(?<![\p{L}_])[+±−]\s?|(?<![\p{L}\p{N}_])[-–](?=\d)|` +
  String.raw`(?<=\(\s?|(?<!\p{L})(?:[TS]|[Cc]urva|[Ss]ec?tor|[Tt]urn|[Cc]orner)\s?\d{1,2}[A-Z]?\s?:\s?|(?<![\p{L}\p{N}])\d{1,2}[A-Z]\s?:\s?)[-–]\s(?=\d{1,3}[.,]\d)`;
const SEGUNDOS = "segundos?|seconds?|segs?|secs?|s";
const RE_SEGUNDOS = new RegExp(`^(?:${SEGUNDOS})$`);
/** "º" só são graus com decimais ("-3,5º"); sem elas, é a RE_ORDINAL que decide. */
const UNIDADES = String.raw`[Kk][Mm]\/[Hh]|[Kk][Mm][Hh]|[Kk][Pp][Hh]|[Mm][Pp][Hh]|m\/s|km|cm|mm|ms|min|kg|m|h|[lL]|x|` +
  String.raw`[Rr][Pp][Mm]|[Pp][Ss][Ii]|[Bb][Aa][Rr]|[Kk][Pp][Aa]|N[mM]|MJ|[gG]|[°º]\s?C|°|(?<=[.,]\d{1,3})º|%|${SEGUNDOS}`;

const RE_BARRA = /(?<![\p{L}\p{N}.,/:])(\d{1,4})\/(\d{1,4})(?:\/(\d{1,4}))?(?![\p{L}\p{N}/]|[.,]\d)/gu;
const RE_SIGLAS_SEGUIDAS = /(?<=\p{L}\p{N}{1,3})[-–/](?=\p{L}{1,3}\p{N})/gu;
const LIGACAO = "(?:e|a|o|u|y|ou|de|para|até|hasta|and|or|to|of)";
/** "1 486 m", "10 000 voltas": milhares com espaço (só com unidade ou nome a seguir). */
const RE_MILHARES = new RegExp(
  `(?<![\\p{L}\\p{N}_.,:/]|\\d{3}\\s)([1-9]\\d?\\s\\d{3}|[1-9]\\d{2}\\s000)(?=(?:(?:[-–]|\\s${LIGACAO}\\s)\\d{1,3}\\s\\d{3})?(?:[.,]\\d{1,3})?(?:\\s?(?:m|km|ms|kg|[Rr][Pp][Mm])${FIM}|\\s(\\p{L}{2,30})))`,
  "gu",
);
/** "20m-30m": a unidade repetida diz-se uma vez, no fim. */
const RE_UNIDADE_REPETIDA = new RegExp(`(?<=\\d)\\s?(${UNIDADES})(?=[-–]${NUM}\\s?\\1${FIM})`, "gu");
const RE_HORAS = new RegExp(`${INICIO}(\\d{1,2}):([0-5]\\d):([0-5]\\d)(?:[.,](\\d{1,3}))?(?!\\p{N}|[:.,]\\p{N})`, "gu");
/** Com o artigo antes ("um 1:44,420", "num 1:44"), que não se pode somar ao "um" do minuto. */
const RE_VOLTA = new RegExp(`(?:(?<![\\p{L}\\p{N}])([Uu][mn]|[Nn]um)\\s)?(${SINAL})?${INICIO}(\\d{1,3}):([0-5]\\d)(?:[.,](\\d{1,3}))?(?!\\p{N}|[:.,]\\p{N})(?:(\\s?)(${SEGUNDOS})${FIM})?`, "gu");
/** Em inglês, "the low 58s" são os tempos de 58, não segundos. */
const RE_CASA_EN = /(?<=(?<!\p{L})(?:in(?:to)?\sthe|low|mid|high)[\s-])([5-9]\d)s(?![\p{L}\p{N}_])/gu;
const RE_MIN_SEG = new RegExp(`(${SINAL})?${INICIO}(\\d{1,2})(?:m|'|\\s?min)\\s?([0-5]\\d)(?:[.,](\\d{1,3}))?\\s?(?:${SEGUNDOS})${FIM}`, "gu");
const RE_ORDINAL = /(?<![\p{L}\p{N}_]|\p{N}[.,])(\d{1,3})(?:(\.?)([ªº])(?!\s?C(?!\p{L}))|(\.?er|st|nd|rd|th)(?![\p{L}\p{N}]))/gu;
/** Inteiro ou nada: com uma unidade desconhecida colada, "24,5xyz" não se parte em "24" e ",5xyz". */
const RE_NUMERO = new RegExp(
  `(?:(?<!\\p{L})(\\p{L}{2,12})\\s)?(${SINAL})?${INICIO}(${NUM})((?:[-–]${NUM}){0,11})(?:\\s?(${UNIDADES})${FIM}|(?![\\p{L}\\p{N}_]|[-–.,]\\d))`,
  "gu",
);
const RE_SIGLA = new RegExp(`${INICIO}(\\p{L}{1,10})(\\d{1,4})(\\p{L}?)(?![\\p{L}\\p{N}_]|[.,]\\d)`, "gu");
const RE_NUMERO_LETRA = new RegExp(`${INICIO}(\\d{1,4})(\\p{L}{1,2})(?![\\p{L}\\p{N}_]|[.,]\\d)`, "gu");

/** O número sem unidade é o primeiro de uma lista que acaba em segundos ("entre 0,2 e 0,3 s"). */
const RE_LISTA_SEGUNDOS = new RegExp(`^(?:(?:,|\\s${LIGACAO})\\s[+\\-−–]?\\d{1,3}[.,]\\d{1,3}){1,6}\\s?(?:${SEGUNDOS})${FIM}`, "u");
const RE_NOME = new RegExp(`^([-–/\\s]${LIGACAO}\\s\\d{1,4})?\\s(\\p{L}{1,30})(?:\\s(\\p{L}{1,30}))?(?:\\s(\\p{L}{1,30}))?`, "iu");
const RE_LISTA_ANTES = new RegExp(`\\s\\d{1,4}(?:(?:,|\\s${LIGACAO})\\s\\d{1,4}){0,8}(?:,|\\s${LIGACAO})\\s$`, "iu");
/** Entre o número e o nome, não dizem o género ("as 2 melhores voltas", "2 foram invalidadas"). */
const NEUTROS =
  /^(?:só|mais|m[áa]s|melhores|piores|seguintes|restantes|mejores|peores|siguientes|são|foram|eram|estão|ficaram|son|fueron|eran|est[áa]n|quedaron)$/iu;
/** O mesmo, mas depois de um artigo é a volta ou a curva com esse número ("a 2 foi boa"). */
const VERBOS_UM = /^(?:é|foi|era|está|ficou|es|fue|quedó)$/iu;
const RE_ARTIGO_UM = /(?<!\p{L})(?:[aà]|na|da|la|el|del|al)\s$/iu;
/** Outras coisas com número ("série 1/3", "la tanda 1"), nas 4 línguas. */
const RE_NUMERADO =
  /(?<!\p{L})(?:s[ée]ries?|tandas?|etapas?|rondas?|partes?|fases?|stints?|grupos?|sess(?:ão|ões)|sesi(?:ón|ones)|objetivos?|pass?os?|tare(?:f?a)s?|pilotos?|equip[aeo]s?|carros?|coches?|sets?|stages?|rounds?|parts?|steps?|sessions?|goals?)\s$/iu;

/** O número é um de uma lista com etiqueta ("voltas 1, 2"). */
const naLista = (antes: string, l: Lingua) => l.etiqueta.test(antes.slice(-80).replace(RE_LISTA_ANTES, " "));

/** O género de um número sem unidade, pelo nome que se segue. A etiqueta logo antes ("volta 2")
 *  ganha; a de uma lista perde para o nome ("na curva 6 e 2 décimas na curva 9"). */
function generoDe(antes: string, depois: string, l: Lingua): Genero {
  const a = antes.slice(-80);
  if (l.etiqueta.test(a)) return "n";
  const m = RE_NOME.exec(depois.slice(0, 120));
  if (!m) return "n";
  const lista = naLista(a, l);
  if (lista && m[1]) return "n";
  for (const [i, p] of [m[2], m[3], m[4]].entries()) {
    if (!p) break;
    if (l.feminino.test(p) || (!lista && l.concorda.test(p))) return "f";
    // "uno o dos metros", mas "un metro".
    if (l.masculino.test(p)) return m[1] ? "n" : "m";
    if (lista) return "n";
    // "1 de las 12", mas não "a 200 de entrada".
    if (i === 0 && p.toLowerCase() === "de" && m[3]?.toLowerCase() === "las") continue;
    if (!NEUTROS.test(p) && !(VERBOS_UM.test(p) && !RE_ARTIGO_UM.test(a))) break;
  }
  return !l.isolado || m[1] || l.isolado.test(m[2]) || /(?<!\p{L})(?:el|la|del|al)\s$/iu.test(a) || RE_NUMERADO.test(a) ? "n" : "m";
}

/** O que se mede em frações, a seguir a "3/4" ("de acelerador", "volta", "a tenth"). */
const RE_FRACAO_DE =
  /^\s(d[aeo]s?|del|of|the|an?(?=\s(?:second|tenth|lap)(?!\p{L}))|voltas?|vueltas?|laps?|curva|segundo|second|d[ée]cim[ao]|tenth|acelerador|travão|travagem|freio|freno|brakes?|braking|throttle|gas|pedal|pista|reta|recta|straight)(?!\p{L})/iu;
const RE_FRACAO_A = /(?<!\p{L})(?:a|ao|até|al|hasta|at|to)\s$/iu;
const RE_FRACAO_ATE = /^\s(?:a|to)\s[123]\/[234](?!\d)/u;

/** "3/4 de acelerador" → "três quartos"; null se for uma contagem ("3/4 voltas", "curvas 3/4"). */
function dizerFracao(f: string, antes: string, depois: string, l: Lingua): string | null {
  const dita = l.fracoes[f];
  if (!dita || naLista(antes, l) || l.etiqueta.test(antes.slice(-80)) || RE_NUMERADO.test(antes.slice(-40))) return null;
  const nome = RE_FRACAO_DE.exec(depois.slice(0, 40))?.[1].toLowerCase();
  if (nome === undefined ? !RE_FRACAO_A.test(antes.slice(-10)) && !RE_FRACAO_ATE.test(depois) : /^(?:voltas|vueltas|laps)$/.test(nome)) return null;
  const de = nome !== undefined && /^d/.test(nome) && !/^d[ée]c/.test(nome);
  if (f === "1/2") return de ? l.metade : nome !== undefined && l.feminino.test(nome) ? l.meia : dita;
  return nome === undefined || de || l === LINGUAS["en-GB"] ? dita : `${dita} de`;
}

function unidadeDe(un: string, l: Lingua): Unidade {
  if (RE_SEGUNDOS.test(un)) return l.segundo;
  if (/^[°º]/.test(un)) return l.unidades["°"];
  const outras: Record<string, Unidade> = { min: l.minuto, h: l.hora, ms: l.milesima, kmh: l.unidades["km/h"], kph: l.unidades["km/h"] };
  return outras[un.toLowerCase()] ?? l.unidades[un.toLowerCase()];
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

/** "the 1:44s" → "the one forty-fours". */
const pluralEn = (s: string) => (s.endsWith("y") ? `${s.slice(0, -1)}ies` : s.endsWith("x") ? `${s}es` : `${s}s`);

/** "um 1:44,420" é "um minuto e…" e "num 1:44" é "num minuto e…": com o artigo e o número,
 *  a voz dizia "um um minuto", que soa a gago. Com mais minutos o artigo cai ("dois minutos
 *  e…", "em dois minutos e…"). */
function comArtigo(artigo: string, tempo: string, sinal: string): string {
  if (sinal) return `${artigo} ${sinal}${tempo}`;
  if (/^u[mn] minuto(?!\p{L})/u.test(tempo)) return artigo + tempo.slice(2);
  if (/^\p{L}+(?: e \p{L}+| y \p{L}+)? minutos(?!\p{L})/u.test(tempo)) {
    const t = artigo.length === 3 ? `em ${tempo}` : tempo;
    return /^\p{Lu}/u.test(artigo) ? t[0].toUpperCase() + t.slice(1) : t;
  }
  return `${artigo} ${tempo}`;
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
  const ditos = nums.map((x, i) => {
    const n = u || "partes" in x || x.dec !== undefined || x.int.length !== 4 ? null : Number(x.int);
    return (n !== null && l === LINGUAS["en-GB"] && !RE_CONTAGEM_EN.test(q.depois) && ano(n)) || dizerNumero(x, l, g === "m" && i < nums.length - 1 ? "n" : g);
  });
  const ultimo = nums[nums.length - 1];
  const unidade = !u ? "" : ` ${"partes" in ultimo || ultimo.dec !== undefined ? u[1] : comUnidade(Number(ultimo.int), u)}`;
  return `${inicio()}${juntar(ditos)}${unidade}`;
}

// ---- Texto ------------------------------------------------------------------------------

function converter(texto: string, l: Lingua): string {
  const en = l === LINGUAS["en-GB"];
  return texto
    .replace(/(^|[\s(+\-−–±])([.,]\d)/g, (_, a: string, b: string) => `${a}0${b}`)
    .replace(/(\d)\s?[x×]\s?(?=\d)/g, "$1 x ")
    // Em inglês os milhares não levam espaço: "turn 6 126 km/h" são dois números.
    .replace(RE_MILHARES, (cru: string, n: string, nome: string | undefined, i: number, todo: string) => {
      const antes = todo.slice(0, i);
      const sim = !en && !l.etiqueta.test(antes.slice(-80)) && !naLista(antes, l) && (nome === undefined || l.feminino.test(nome) || l.masculino.test(nome));
      return sim ? n.replace(/\s/, "") : cru;
    })
    // Dois números seguidos colavam-se: "T9 0,042 s" ouvia-se "T novecentos e quarenta e dois".
    .replace(/(\d[A-Z]?)\s(?=\d)/g, "$1, ")
    .replace(RE_UNIDADE_REPETIDA, "")
    .replace(RE_BARRA, (cru: string, a: string, b: string, c: string | undefined, i: number, todo: string) =>
      dizerFracao(cru, todo.slice(0, i), todo.slice(i + cru.length), l) ??
        (c === undefined && Number(a) >= Number(b) ? `${a}, ${b}` : [a, b, c].filter(Boolean).join(l.de)))
    .replace(RE_SIGLAS_SEGUIDAS, ", ")
    .replace(RE_HORAS, (_, h: string, m: string, s: string, dec?: string) =>
      `${l.inteiro(Number(h), l.hora[2])} ${comUnidade(Number(h), l.hora)}, ` +
      `${l.inteiro(Number(m), l.minuto[2])} ${comUnidade(Number(m), l.minuto)}${l.e}${
        dec && !zeros(dec) ? `${l.inteiro(Number(s), "n")} ${l.virgula} ${algarismos(dec, l)}` : dizerSegundos(s, undefined, l).texto
      }`)
    .replace(RE_VOLTA, (_, artigo: string | undefined, sinal: string | undefined, m: string, s: string, dec?: string, espaco?: string, un?: string) => {
      if (artigo) return comArtigo(artigo, dizerVolta(m, s, dec ?? "0", l), sinalDe(sinal, l));
      const v = dizerVolta(m, s, dec, l);
      if (en && un === "s" && !espaco && !dec && Number(m) > 0) return `${sinalDe(sinal, l)}${pluralEn(v)}`;
      return `${sinalDe(sinal, l)}${v}${un && !v.endsWith(l.segundo[1]) && Number(m) > 0 ? ` ${l.segundo[1]}` : ""}`;
    })
    .replace(RE_MIN_SEG, (_, sinal: string | undefined, m: string, s: string, dec?: string) =>
      `${sinalDe(sinal, l)}${dizerVolta(m, s, dec ?? "0", l)}`)
    .replace(RE_CASA_EN, (cru: string, n: string) => (en ? pluralEn(l.inteiro(Number(n), "n")) : cru))
    .replace(RE_ORDINAL, (cru: string, d: string, ponto: string | undefined, genero: string | undefined, sufixo: string | undefined, i: number, todo: string) => {
      const n = Number(d);
      const primer = l === LINGUAS["es-ES"] ? { 1: "primer", 3: "tercer" }[n] : undefined;
      if (genero) {
        // "45º" sem ponto e "-3º" são graus mal escritos, não o quadragésimo quinto.
        if (genero === "º" && !ponto && (n > 30 || /(?<![\p{L}\p{N}ªº])[-–+−±]$/u.test(todo.slice(0, i)))) return `${d}°`;
        const nome = /^\s(\p{L}{1,30})/u.exec(todo.slice(i + cru.length))?.[1];
        const contado = l.isolado !== undefined && nome !== undefined && !l.isolado.test(nome);
        if (genero === "º" && contado && primer) return primer;
        return l.ordinal(n, genero === "ª") ?? l.inteiro(n, genero === "ª" ? "f" : contado ? "m" : "n");
      }
      if (sufixo?.endsWith("er")) return primer ?? cru;
      return en ? l.ordinal(n, false) ?? cru : cru;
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
  // Sem separar um número do que vem antes ("T6: - 0,271 s", "voltas 1, 2").
  for (const parte of texto.split(/(?<=[.!?…;,:]\s)(?![-–+−±\d])/)) {
    falta -= parte.length;
    const p = converter(parte, l);
    dito += dito.length + p.length + falta <= max ? p : parte;
  }
  return dito;
}
