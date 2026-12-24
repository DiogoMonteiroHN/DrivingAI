// Do texto escrito ao que a voz da ElevenLabs diz: os tempos por extenso e às décimas, como na
// rádio ("1:35,306" → "um minuto e trinta e cinco vírgula três"). O ecrã fica com as milésimas.
//
// O modelo em uso (eleven_turbo_v2_5) não prepara os números: medido em dezembro de 2026, os
// tempos em algarismos saíam gaguejados ou sem as decimais em pt-PT e es-ES; por extenso saem
// certos nas 4 línguas. Mandar também `language_code` não os corrigia.
//
// A app já manda os seus textos assim (agent/crates/engineer/src/para_voz.rs, as mesmas palavras
// e o mesmo arredondamento; casos comuns em docs/localizacao/tempos-ditos.json). Aqui apanha-se
// o resto: o debrief do site, com o que a IA escreve ("1,225 s", "+0,3 s", "120 ms"), e as
// versões antigas da app. Numa língua sem palavras aqui, o texto fica como está.

interface Palavras {
  decimal: "," | ".";
  /** 0 a 19 (ou mais) sem regra; depois vêm as dezenas. */
  simples: string[];
  dezenas: string[];
  liga: string;
  virgula: string;
  /** Troca o fim de um número para o feminino. */
  feminino: [string, string][];
  minuto: (n: string, um: boolean, segundos: string) => string;
  segundos: [string, string];
  /** Singular e plural de décima, centésima e milésima, e se são femininos. */
  partes: [string, string][];
  partesFemininas: boolean;
  /** "um segundo e duas décimas" (senão "one point two seconds"). */
  juntaDecimas: boolean;
  mais: string;
  menos: string;
  a: string;
}

const PT = "zero um dois três quatro cinco seis sete oito nove dez onze doze treze catorze quinze dezasseis dezassete dezoito dezanove".split(" ");
const PT_PT: Palavras = {
  decimal: ",",
  simples: PT,
  dezenas: "vinte trinta quarenta cinquenta sessenta setenta oitenta noventa".split(" "),
  liga: " e ",
  virgula: "vírgula",
  feminino: [["um", "uma"], ["dois", "duas"]],
  minuto: (n, um, s) => `${um ? "um minuto" : `${n} minutos`}${s && ` e ${s}`}`,
  segundos: ["um segundo", "segundos"],
  partes: [["décima", "décimas"], ["centésima", "centésimas"], ["milésima", "milésimas"]],
  partesFemininas: true,
  juntaDecimas: true,
  mais: "mais",
  menos: "menos",
  a: "a",
};
const PALAVRAS: Record<string, Palavras> = {
  "pt-PT": PT_PT,
  "pt-BR": {
    ...PT_PT,
    simples: PT.map((p) => ({ catorze: "quatorze", dezasseis: "dezesseis", dezassete: "dezessete", dezanove: "dezenove" })[p] ?? p),
    partes: [["décimo", "décimos"], ["centésimo", "centésimos"], ["milésimo", "milésimos"]],
    partesFemininas: false,
  },
  "es-ES": {
    decimal: ",",
    simples: ("cero uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciséis diecisiete dieciocho diecinueve " +
      "veinte veintiuno veintidós veintitrés veinticuatro veinticinco veintiséis veintisiete veintiocho veintinueve").split(" "),
    dezenas: "veinte treinta cuarenta cincuenta sesenta setenta ochenta noventa".split(" "),
    liga: " y ",
    virgula: "coma",
    feminino: [["uno", "una"]],
    minuto: (n, um, s) => `${um ? "un minuto" : `${n} minutos`}${s && ` y ${s}`}`,
    segundos: ["un segundo", "segundos"],
    partes: [["décima", "décimas"], ["centésima", "centésimas"], ["milésima", "milésimas"]],
    partesFemininas: true,
    juntaDecimas: true,
    mais: "más",
    menos: "menos",
    a: "a",
  },
  "en-GB": {
    decimal: ".",
    simples: "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(" "),
    dezenas: "twenty thirty forty fifty sixty seventy eighty ninety".split(" "),
    liga: "-",
    virgula: "point",
    feminino: [],
    minuto: (n, um, s) => `${um ? "one minute" : `${n} minutes`}${s && ` ${s}`}`,
    segundos: ["one second", "seconds"],
    partes: [["tenth", "tenths"], ["hundredth", "hundredths"], ["thousandth", "thousandths"]],
    partesFemininas: false,
    juntaDecimas: false,
    mais: "plus",
    menos: "minus",
    a: "to",
  },
};

/** Milissegundos em décimas, à mais próxima (59 960 → 600: um minuto certo, nunca "59 vírgula dez"). */
const decimas = (ms: number) => Math.floor((ms + 50) / 100);
/** "3" → 300 ms, "306" → 306 ms (as casas a mais de três não contam). */
const fracao = (d: string) => Number(d.slice(0, 3).padEnd(3, "0"));

export function paraVoz(texto: string, lingua: string): string {
  const p = Object.hasOwn(PALAVRAS, lingua) ? PALAVRAS[lingua] : undefined;
  if (!p) return texto;

  /** 0 a 99 por extenso; o resto fica em algarismos. */
  const extenso = (n: number): string => {
    if (n < p.simples.length) return p.simples[n];
    if (n > 99) return String(n);
    const u = n % 10;
    return p.dezenas[Math.floor(n / 10) - 2] + (u ? p.liga + p.simples[u] : "");
  };
  const feminino = (n: number): string => {
    const m = extenso(n);
    const t = p.feminino.find(([de]) => m.endsWith(de));
    return t ? m.slice(0, -t[0].length) + t[1] : m;
  };
  const volta = (ms: number): string => {
    const t = decimas(ms);
    const min = Math.floor(t / 600);
    const s = `${extenso(Math.floor((t % 600) / 10))} ${p.virgula} ${extenso(t % 10)}`;
    return min ? p.minuto(extenso(min), min === 1, s) : s;
  };
  const inteiros = (s: number) => (s === 1 ? p.segundos[0] : `${extenso(s)} ${p.segundos[1]}`);
  /** Segundos com unidade: "cinco décimas", "um segundo e duas décimas", "doze vírgula quatro segundos". */
  const comUnidade = (ms: number): string => {
    const t = decimas(ms);
    if (t >= 600) return volta(ms);
    if (t >= 100) return `${volta(ms)} ${p.segundos[1]}`;
    const parte = (n: number, casa: number) =>
      `${p.partesFemininas ? feminino(n) : extenso(n)} ${p.partes[casa][n === 1 ? 0 : 1]}`;
    if (t === 0 && ms > 0) {
      const c = Math.floor((ms + 5) / 10);
      return c ? parte(c, 1) : parte(ms, 2);
    }
    const [s, d] = [Math.floor(t / 10), t % 10];
    if (d === 0) return inteiros(s);
    if (s === 0) return parte(d, 0);
    return p.juntaDecimas
      ? `${inteiros(s)}${p.liga}${parte(d, 0)}`
      : `${extenso(s)} ${p.virgula} ${extenso(d)} ${p.segundos[1]}`;
  };

  const sinal = (s: string | undefined) => (!s ? "" : s === "+" ? `${p.mais} ` : `${p.menos} `);
  const dec = p.decimal === "," ? "," : "\\.";
  // Um número só começa a seguir a um espaço, parêntesis ou aspas (não em "F1.5" nem "1.234,5").
  const ini = "(?<![\\p{L}\\p{N}.,:+\\-−–])";
  const fim = "(?![\\p{L}\\p{N}]|[.,:]\\d)";
  const seg = "\\s?(?:s|segs?|secs?|segundos?|seconds?)";
  /** As palavras antes de "0,3 s" que passam para o feminino com "décimas". */
  const concorda = "(?:[Tt]odos )?(?:[Oo]s|[dn]os|aos|pelos|[Ll]os|[Oo]utros|[Oo]tros|[Ee]sos|[Ee]stos|[Aa]quellos|[Ee]sses|[Ee]stes|[Aa]queles|[dn](?:esses|estes|aqueles))";
  const re = (r: string) => new RegExp(r, "gu");

  return texto
    // "0,2-0,3 s", "0,2 a 0,3 s": a unidade vale para os dois.
    .replace(
      re(`${ini}(\\d{1,2}${dec}\\d{1,3})(?:\\s?[-–]\\s?|( (?:a|e|ou|y|o|to|and|or) ))(\\d{1,2}${dec}\\d{1,3})(${seg})${fim}`),
      (_, a: string, meio: string | undefined, b: string, u: string) => `${a}${u}${meio ?? ` ${p.a} `}${b}${u}`,
    )
    // "1:45,1-1:44,4": de um tempo ao outro.
    .replace(re("(:[0-5]\\d[.,]\\d{1,3})\\s?[-–]\\s?(?=\\d{1,2}:[0-5]\\d[.,]\\d)"), `$1 ${p.a} `)
    // "1:44,420", "1:44.420", "1:44,420 s" e, até 9 minutos, "1:44".
    .replace(
      re(`(?:(?<![\\p{L}\\p{N}])([Uu][mn]|[Nn]um) )?${ini}(\\d{1,2}):([0-5]\\d)(?:[.,](\\d{1,3}))?(?:${seg})?${fim}`),
      (tudo, artigo: string | undefined, m: string, s: string, d?: string) => {
        const ms = (Number(m) * 60 + Number(s)) * 1000;
        if (Number(m) > 59) return tudo;
        if (d === undefined && (Number(m) < 1 || m.length > 1)) return tudo;
        const dito = d !== undefined
          ? volta(ms + fracao(d))
          : p.minuto(extenso(Number(m)), m === "1", Number(s) ? extenso(Number(s)) : "");
        if (!artigo) return dito;
        // "um 1:44,420" é "um minuto e…" e "num 1:44" é "num minuto e…": com o artigo e o
        // número, a voz dizia "um um minuto", que soa a gago.
        if (/^u[mn] minuto /.test(dito)) return artigo + dito.slice(2);
        return (artigo.length === 3 ? "em " : "") + dito;
      },
    )
    // "1 minuto e 35,306 segundos", "1 minute 35.306".
    .replace(
      re(`${ini}(\\d{1,2}) (?:minutos? [ey]|minutes?) ([0-5]?\\d)${dec}(\\d{1,3})(?:${seg})?${fim}`),
      (_, m: string, s: string, d: string) => volta((Number(m) * 60 + Number(s)) * 1000 + fracao(d)),
    )
    // "120 ms", "1,225 s", "+0,3 segundos", "unos 0,2 segundos".
    .replace(re(`(?<![\\p{L}\\p{N}.,:])([+\\-−])?(\\d{1,4})\\s?ms${fim}`), (_, s: string | undefined, n: string) => sinal(s) + comUnidade(Number(n)))
    .replace(
      re(`((?<![\\p{L}\\p{N}])(?:[Uu]ns|[Uu]nos|${concorda}) )?(?<![\\p{L}\\p{N}.,:])([+\\-−])?(\\d{1,3})[.,](\\d{1,3})${seg}${fim}`),
      (_, antes: string | undefined, s: string | undefined, n: string, d: string) => {
        const ms = Number(n) * 1000 + fracao(d);
        // As palavras que concordavam com "segundos": "unos 0,2 s" → "cerca de dos décimas",
        // "outros 0,3 s" → "outras três décimas", "os 0,3 s" → "as três décimas".
        const liga = antes && /^un/i.test(antes)
          ? antes[0] === "U" ? "Cerca de " : "cerca de "
          : antes && ms < 950 && p.partesFemininas
            ? antes.replace("aos ", "às ").replace("Os ", "As ").replace(/os /g, "as ").replace("es ", "as ")
            : antes ?? "";
        return liga + sinal(s) + comUnidade(ms);
      },
    )
    // "10 s" → "10 segundos" (a letra solta lia-se "ésse").
    .replace(re(`(?<![\\p{L}\\p{N}.,:])(\\d{1,3})\\s?s${fim}`), (_, n: string) => (n === "1" ? p.segundos[0] : `${n} ${p.segundos[1]}`))
    // As outras decimais: "2,3 por cento", "1,4 voltas"; com milésimas é um tempo ("32,145").
    .replace(
      re(`(?<![\\p{L}\\p{N}.,:])([+\\-−])?(\\d{1,2})${dec}(\\d{1,3})(?=( (?:voltas?|vueltas?)(?![\\p{L}]))?)${fim}`),
      (_, s: string | undefined, n: string, d: string, voltas?: string) => {
        if (d.length === 3) return sinal(s) + volta(Number(n) * 1000 + fracao(d));
        const palavra = voltas ? feminino : extenso;
        // "2,05" → "dois vírgula zero cinco"; em inglês, sempre um a um ("one point two five").
        const umAUm = d.length === 2 && (d[0] === "0" || !p.juntaDecimas);
        const casas = umAUm ? `${extenso(Number(d[0]))} ${palavra(Number(d[1]))}` : palavra(Number(d));
        return `${sinal(s)}${palavra(Number(n))} ${p.virgula} ${casas}`;
      },
    );
}
